use miette::NamedSource;

use crate::{
    ast::{AssignmentOperator, AssignmentStatement},
    compiler::compile::{Compiler, CompilerError},
    Opcode,
};

impl<'a> Compiler<'a> {
    pub fn assignment_statement(
        &mut self,
        assign: AssignmentStatement,
    ) -> miette::Result<(), CompilerError> {
        let (location, is_mutable) = self.resolve_symbol(&assign.name.name).ok_or_else(|| {
            CompilerError::UndefinedVariable {
                name: assign.name.name.clone(),
                span: assign.name.span,
                src: NamedSource::new(self.file_name, self.source.to_string()),
            }
        })?;

        if !is_mutable {
            return Err(CompilerError::ImmutableVariable {
                name: assign.name.name,
                span: assign.name.span,
                src: NamedSource::new(self.file_name, self.source.to_string()),
            });
        }

        match assign.operator {
            AssignmentOperator::Assign => {
                self.compile_expression(assign.value)?;
            }
            AssignmentOperator::PlusAssign => {
                self.emit_get_op_for_location(location, &assign.name.name, assign.name.span);
                self.compile_expression(assign.value)?;
                self.chunk.write_byte(Opcode::Add as u8, assign.span);
            }
        }

        self.emit_set_op_for_location(location, assign.name.name, assign.span);

        // --- THE FIX ---
        // A statement should not leave any net result on the stack.
        // Pop the final value of the assignment.
        self.chunk.write_byte(Opcode::Pop as u8, assign.span);
        
        Ok(())
    }
}
