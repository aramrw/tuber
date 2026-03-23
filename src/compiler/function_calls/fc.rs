use std::sync::Arc;

use rapidhash::fast::RapidHashMap as HashMap;

use crate::{
    Opcode,
    ast::{Expression, FunctionCallExpression, Identifier},
    compiler::compile::{BuiltinFunction, Compiler, CompilerError, Global},
    heap::EnumDefinition,
};

impl<'a> Compiler<'a> {
    pub fn function_call_expression_branch(
        &mut self,
        fce: FunctionCallExpression,
    ) -> miette::Result<(), CompilerError> {
        let span = fce.span;

        // --- START NEW LOGIC: Check for Enum Construction ---
        if let Expression::Path(path) = &*fce.callee {
            // 1. Look up the tag and copy it as a value, immediately dropping the borrow on `self`
            let tag_opt = self
                .enum_definitions
                .get(&path.base.name)
                .and_then(|def| def.variants.get(&path.member.name).copied());

            // 2. Now `self` is completely free to be mutated!
            if let Some(tag) = tag_opt {
                // This is a valid enum constructor call, e.g., `color::white(...)`

                if fce.arguments.len() != 1 {
                    return Err(CompilerError::InvalidArgumentCount {
                        name: format!("{}::{}", path.base.name, path.member.name),
                        expected: 1,
                        got: fce.arguments.len(),
                        span: fce.span,
                        src: self.named_source.clone(),
                    });
                }

                // Compile the argument first. This places the payload on the stack.
                self.compile_expression(fce.arguments[0].clone())?;

                // Emit the opcode to build the enum.
                self.chunk.write_byte(Opcode::BuildEnum as u8, span);
                self.chunk.write_byte(tag, span); // Write the copied variant's tag.

                // We're done; bypass all other function call logic.
                return Ok(());
            }
            // If it is a Path but NOT an enum (like math::abs), we DO NOT panic.
            // We just fall through to the regular function call logic below!
        }
        // --- END NEW LOGIC ---

        // --- NEW LOGIC: Check for empty and built-in functions FIRST ---
        if let Expression::Identifier(ident) = &*fce.callee {
            let name = &ident.name;

            // Check 1: Is this a call to a registered empty function?
            if let Some(global) = self.globals.read().get(name) {
                if let Global::EmptyFunction { declaration_span } = global {
                    // If so, emit our specific compile-time error.
                    return Err(CompilerError::CallToEmptyFunction {
                        name: name.clone(),
                        span: fce.span, // The span of the entire call expression, e.g., `test()`
                        declaration_span: *declaration_span,
                        src: self.named_source.clone(),
                    });
                }
            }

            // Check 2: Is this a built-in function?
            if let Some(builtin) = self.builtins.get(name.as_str()) {
                match builtin {
                    BuiltinFunction::Log => {
                        for arg in &fce.arguments {
                            self.compile_expression(arg.clone())?;
                        }
                        self.chunk.write_byte(Opcode::Log as u8, span);
                        self.chunk.write_byte(fce.arguments.len() as u8, span);
                        return Ok(());
                    }
                    BuiltinFunction::TypeOf => {
                        if fce.arguments.len() != 1 {
                            return Err(CompilerError::InvalidArgumentCount {
                                name: "typeof".into(),
                                expected: 1,
                                got: fce.arguments.len(),
                                span,
                                src: self.named_source.clone(),
                            });
                        }
                        self.compile_expression(fce.arguments[0].clone())?;
                        self.chunk.write_byte(Opcode::TypeOf as u8, span);
                        return Ok(());
                    }
                    BuiltinFunction::EnumConstructor => {
                        // This case can be left as is.
                        if fce.arguments.len() != 1 {
                            return Err(CompilerError::InvalidArgumentCount {
                                name: "typeof".into(), // You might want to fix this error message text
                                expected: 1,
                                got: fce.arguments.len(),
                                span,
                                src: self.named_source.clone(),
                            });
                        }
                        self.compile_expression(fce.arguments[0].clone())?;
                        self.chunk.write_byte(Opcode::BuildEnum as u8, span);
                        self.chunk.write_byte(0, span);
                        // Assuming this doesn't need to return
                    }
                }
            }
        }

        // --- REGULAR FUNCTION CALL COMPILATION ---
        // This part now only runs for user-defined, non-empty functions.

        // First, compile the callee expression. This pushes the function object onto the stack.
        let callee_compilation_result = self.compile_expression(*fce.callee.clone());

        // Handle the case where the function truly doesn't exist.
        if let Err(e) = callee_compilation_result {
            if let (CompilerError::UndefinedVariable { .. }, Expression::Identifier(ident)) =
                (&e, &*fce.callee)
            {
                return Err(CompilerError::UndefinedFunction {
                    name: ident.name.clone(),
                    span: ident.span,
                    src: self.named_source.clone(),
                });
            }
            return Err(e);
        }

        // Compile arguments and emit the call instruction.
        let arg_count = fce.arguments.len();
        for arg in fce.arguments {
            self.compile_expression(arg)?;
        }

        self.chunk.write_byte(Opcode::Call as u8, span);
        self.chunk.write_byte(arg_count as u8, span);
        Ok(())
    }
}
