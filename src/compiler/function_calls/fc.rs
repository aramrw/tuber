use crate::{
    Opcode,
    ast::{Expression, FunctionCallExpression, Identifier},
    compiler::compile::{BuiltinFunction, Compiler, CompilerError},
};

impl<'a> Compiler<'a> {
    pub fn function_call_expression_branch(
        &mut self,
        fce: FunctionCallExpression,
    ) -> miette::Result<(), CompilerError> {
        let span = fce.span;

        // --- Built-in Function Handling (No Change) ---
        if let Expression::Identifier(Identifier { ref name, .. }) = *fce.callee {
            if let Some(builtin) = self.builtins.get(name.as_str()) {
                match builtin {
                    BuiltinFunction::Log => {
                        for arg in &fce.arguments {
                            self.compile_expression(arg.clone())?;
                        }

                        self.chunk.write_byte(Opcode::Log as u8, span);
                        self.chunk.write_byte(fce.arguments.len() as u8, span);

                        // --- THE FIX ---
                        // Remove this workaround. The VM's Opcode::Log now handles pushing
                        // the return value, making the implementation cleaner and more robust.
                        // let null_idx = self.chunk.add_constant(Value::Null);
                        // self.emit_constant(null_idx, span);

                        return Ok(());
                    }
                    BuiltinFunction::TypeOf => {
                        // gaurd clause
                        if fce.arguments.len() != 1 {
                            return Err(CompilerError::InvalidArgumentCount {
                                name: "type_of".into(),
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
                        if fce.arguments.len() != 1 {
                            return Err(CompilerError::InvalidArgumentCount {
                                name: "type_of".into(),
                                expected: 1,
                                got: fce.arguments.len(),
                                span,
                                src: self.named_source.clone(),
                            });
                        }
                        self.compile_expression(fce.arguments[0].clone())?;

                        self.chunk.write_byte(Opcode::BuildEnum as u8, span);
                        self.chunk.write_byte(0, span);
                    }
                }
            }
        }

        // First, try to compile the callee expression.
        let callee_compilation_result = self.compile_expression(*fce.callee.clone());

        // Check if compiling the callee failed.
        if let Err(e) = callee_compilation_result {
            if let (CompilerError::UndefinedVariable { .. }, Expression::Identifier(ident)) =
                (&e, &*fce.callee)
            {
                // If so, return our new, more specific error.
                return Err(CompilerError::UndefinedFunction {
                    name: ident.name.clone(),
                    // Use the span of the identifier itself for a more precise error location
                    span: ident.span,
                    src: self.named_source.clone(),
                });
            }
            // If the pattern doesn't match, propagate the original error.
            return Err(e);
        }

        // If compiling the callee succeeded, proceed with compiling arguments and emitting bytecode.
        let arg_count = fce.arguments.len();
        for arg in fce.arguments {
            self.compile_expression(arg)?;
        }

        self.chunk.write_byte(Opcode::Call as u8, span);
        self.chunk.write_byte(arg_count as u8, span);
        Ok(())
    }
}
