use std::error::Error;

use miette::NamedSource;

use crate::{
    Opcode, PrimitiveValue,
    ast::{Expression, FunctionCallExpression, Identifier},
    compiler::compile::{Compiler, CompilerError},
};

impl<'a> Compiler<'a> {
    pub fn function_call_expression_branch(
        &mut self,
        fce: FunctionCallExpression,
    ) -> miette::Result<(), CompilerError> {
        let span = fce.span;

        // --- Built-in Function Handling (No Change) ---
        if let Expression::Identifier(Identifier { ref name, .. }) = *fce.callee {
            match name.as_str() {
                "log" => {
                    for arg in &fce.arguments {
                        self.compile_expression(arg.clone())?;
                    }

                    self.chunk.write_byte(Opcode::Log as u8, span);
                    self.chunk.write_byte(fce.arguments.len() as u8, span);

                    let null_idx = self.chunk.add_constant(PrimitiveValue::Null);
                    self.emit_constant(null_idx, span);

                    return Ok(());
                }
                "type_of" => {
                    if fce.arguments.len() != 1 {
                        return Err(CompilerError::InvalidArgumentCount {
                            name: "type_of".into(),
                            expected: 1,
                            got: fce.arguments.len(),
                            span,
                            src: NamedSource::new(self.file_name, self.source.to_string()),
                        });
                    }

                    // Explicitly resolve the identifier before compiling the expression.
                    // This is a workaround to see if it forces the symbol to be resolved correctly.
                    if let Expression::Identifier(id) = fce.arguments[0].clone() {
                        let (location, _) = self.resolve_symbol(&id.name).ok_or_else(|| {
                            CompilerError::UndefinedVariable {
                                name: id.name.clone(),
                                span: id.span,
                                src: NamedSource::new(self.file_name, self.source.to_string()),
                            }
                        })?;
                        // If resolved, then compile the expression.
                        self.emit_get_op_for_location(location, &id.name, id.span);
                    } else {
                        // If it's not an identifier, just compile the expression normally.
                        self.compile_expression(fce.arguments[0].clone())?;
                    }

                    self.chunk.write_byte(Opcode::TypeOf as u8, span);
                    return Ok(());
                }
                // This now correctly falls through to the generic logic
                &_ => {}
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
                    src: NamedSource::new(self.file_name, self.source.to_string()),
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
