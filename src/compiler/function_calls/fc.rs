use miette::NamedSource;

use crate::{
    Opcode, PrimitiveValue,
    ast::{
        Expression, FunctionCallExpression, Identifier,
    },
    compiler::compile::{Compiler, CompilerError},
};

impl<'a> Compiler<'a> {
    pub fn function_call_expression_branch(
        &mut self,
        fce: FunctionCallExpression,
    ) -> miette::Result<(), CompilerError> {
        let span = fce.span;
        if let Expression::Identifier(Identifier { ref name, .. }) = *fce.callee {
            if name == "log" {
                // ... argument checking ...

                for arg in &fce.arguments {
                    self.compile_expression(arg.clone())?;
                }

                self.chunk.write_byte(Opcode::Log as u8, span);
                self.chunk.write_byte(fce.arguments.len() as u8, span);

                // An expression MUST leave a value on the stack. log returns null.
                let null_idx = self.chunk.add_constant(PrimitiveValue::Null);
                self.emit_constant(null_idx, span);

                return Ok(());
            } else if name == "type_of" {
                if fce.arguments.len() != 1 {
                    return Err(CompilerError::InvalidArgumentCount {
                        name: "type_of".to_string(),
                        expected: 1,
                        got: fce.arguments.len(),
                        span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    })?;
                }

                self.compile_expression(fce.arguments[0].clone())?;
                self.chunk.write_byte(Opcode::TypeOf as u8, span);
                return Ok(());
            }
        }

        // Generic function call logic
        self.compile_expression(*fce.callee)?;
        let arg_count = fce.arguments.len();
        for arg in fce.arguments {
            self.compile_expression(arg)?;
        }

        self.chunk.write_byte(Opcode::Call as u8, span);
        self.chunk.write_byte(arg_count as u8, span);
        Ok(())
    }
}
