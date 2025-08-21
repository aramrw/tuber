use crate::{
    Compiler, Opcode,
    ast::{IfStatement, LoopStatement, Statement, WhileStatement},
    compiler::compile::CompilerError,
};

impl<'a> Compiler<'a> {
    pub fn compile_loop_statement(
        &mut self,
        loop_stmt: LoopStatement,
    ) -> miette::Result<(), CompilerError> {
        let loop_start = self.chunk.code.len();
        let span = loop_stmt.span;

        self.begin_scope();
        self.break_points.push(Vec::new());
        for s in loop_stmt.body {
            self.compile_statement(s)?;
        }
        self.end_scope(span);

        self.chunk.write_byte(Opcode::Jump as u8, span);
        self.chunk.write_u16(loop_start as u16, span);

        if let Some(points) = self.break_points.pop() {
            for point in points {
                self.patch_jump(point);
            }
        }
        Ok(())
    }
    pub fn compile_while_statement(
        &mut self,
        while_stmt: WhileStatement,
    ) -> miette::Result<(), CompilerError> {
        let loop_start = self.chunk.code.len();
        let span = while_stmt.span;
        self.compile_expression(while_stmt.condition)?;
        let exit_jump = self.emit_jump(Opcode::JumpIfFalse, span);

        // Compile body in a new scope
        self.begin_scope();
        self.break_points.push(Vec::new());

        let body_len = while_stmt.body.len();
        for (i, s) in while_stmt.body.into_iter().enumerate() {
            // If this is the last statement AND it's an expression,
            // compile it without the trailing Pop.
            if i == body_len - 1 {
                if let Statement::Expression(expr) = s {
                    self.compile_expression(expr)?;
                } else {
                    // Not an expression, so compile as a normal statement.
                    self.compile_statement(s)?;
                }
            } else {
                // Not the last statement, compile normally.
                self.compile_statement(s)?;
            }
        }

        self.end_scope(span);

        self.chunk.write_byte(Opcode::Jump as u8, span);
        self.chunk.write_u16(loop_start as u16, span); // Jump back to the condition

        self.patch_jump(exit_jump);

        if let Some(points) = self.break_points.pop() {
            for point in points {
                self.patch_jump(point);
            }
        }
        Ok(())
    }

    pub fn compile_if_statement(
        &mut self,
        if_stmt: IfStatement,
    ) -> miette::Result<(), CompilerError> {
        let span = if_stmt.span;
        self.compile_expression(if_stmt.condition)?;
        let then_jump = self.emit_jump(Opcode::JumpIfFalse, span);

        // Compile then branch in a new scope
        self.begin_scope();
        for s in if_stmt.then_branch {
            self.compile_statement(s)?;
        }
        self.end_scope(span);

        let else_jump = if if_stmt.else_branch.is_some() {
            self.emit_jump(Opcode::Jump, span)
        } else {
            0 // Placeholder, will not be used if no else branch
        };

        self.patch_jump(then_jump);

        if let Some(else_branch) = if_stmt.else_branch {
            // Compile else branch in a new scope
            self.begin_scope();
            for s in else_branch {
                self.compile_statement(s)?;
            }
            self.end_scope(span);
            self.patch_jump(else_jump);
        }
        Ok(())
    }
}
