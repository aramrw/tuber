use miette::SourceSpan;

use crate::{
    ast::{AssignmentOperator, AssignmentStatement, MemberAssignmentStatement}, compiler::compile::{Compiler, CompilerError, SymbolLocation}, heap, Opcode, Value
};

impl<'a> Compiler<'a> {
    pub fn emit_set_op_for_location(
        &mut self,
        location: SymbolLocation,
        name: String,
        span: SourceSpan,
    ) {
        match location {
            SymbolLocation::Local(slot) => {
                self.emit_byte_or_u16_opcode(Opcode::SetLocal, Opcode::SetLocal16, slot, span);
            }
            SymbolLocation::Global => {
                // --- FIX ---
                let name_obj = crate::heap::Object::String(name);
                let obj_idx = self.heap.add_object(name_obj);
                let name_idx = self.chunk.add_constant(Value::Object(obj_idx));
                self.emit_byte_or_u16_opcode(
                    Opcode::SetGlobal,
                    Opcode::SetGlobal16,
                    name_idx,
                    span,
                );
            }
        }
    }
    pub fn member_assignment(
        &mut self,
        assign: MemberAssignmentStatement,
    ) -> miette::Result<(), CompilerError> {
        // 1. Compile the object whose field is being set.
        self.compile_expression(*assign.object)?;
        // 2. Compile the value to be assigned.
        self.compile_expression(assign.value)?;

        // 3. Add the field name as a string constant.
        let field_name_obj = heap::Object::String(assign.member.name);
        let field_name_idx = self.heap.add_object(field_name_obj);
        let const_idx = self.chunk.add_constant(Value::Object(field_name_idx));

        // 4. Emit the SetField opcode.
        self.chunk.write_byte(Opcode::SetField as u8, assign.span);
        self.chunk.write_byte(const_idx as u8, assign.span);

        // 5. Assignment is a statement, so pop the result.
        self.chunk.write_byte(Opcode::Pop as u8, assign.span);
        Ok(())
    }
    pub fn assignment_statement(
        &mut self,
        assign: AssignmentStatement,
    ) -> miette::Result<(), CompilerError> {
        let (location, is_mutable) = self.resolve_symbol(&assign.name.name).ok_or_else(|| {
            CompilerError::UndefinedVariable {
                name: assign.name.name.clone(),
                span: assign.name.span,
                src: self.named_source.clone(),
            }
        })?;

        if !is_mutable {
            return Err(CompilerError::ImmutableVariable {
                name: assign.name.name,
                span: assign.name.span,
                src: self.named_source.clone(),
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
        //self.chunk.write_byte(Opcode::Pop as u8, assign.span);

        Ok(())
    }
}
