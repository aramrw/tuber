pub mod assignment;
pub mod control_flow;
pub mod declaration;
pub mod fn_statement;

use crate::{
    CLI, DebugLvl, Opcode, Value,
    ast::Statement,
    compiler::compile::{Compiler, CompilerError},
};

impl<'a> Compiler<'a> {
    pub fn compile_statement(&mut self, statement: Statement) -> miette::Result<(), CompilerError> {
        if matches!(CLI.debug_lvl, Some(DebugLvl::Verbose)) {
            println!(
                "\n[Compiler] Compiling statement: {:?}\n  - Scope Depth: {}\n  - Locals Before: {:?}",
                statement, self.scope_depth, self.locals
            );
        }

        self.last_span = statement.span();
        match statement {
            Statement::Function(func) => {
                // Compile the function body and create a function object.
                self.compile_function_statement(func)?;
            }
            Statement::Block(block_stmt) => {
                self.begin_scope();
                let span = block_stmt.span;
                for s in block_stmt.statements {
                    self.compile_statement(s)?;
                }
                self.end_scope(span);
            }
            Statement::Impl(impl_stmt) => {
                let type_name = impl_stmt.name.name;
                for mut method in impl_stmt.methods {
                    // Mangle the name: `len` becomes `Vector::len`
                    let mangled_name = format!("{}::{}", type_name, method.name.name);
                    method.name.name = mangled_name;

                    // Now compile it like a regular function statement
                    self.compile_function_statement(method)?;
                }
            }
            Statement::EnumDeclaration(decl) => self.compile_enum_declaration(decl)?,
            Statement::Match(match_stmt) => self.compile_match_statement(match_stmt)?,
            Statement::Let(ls) => self.compile_let_statement(ls)?,
            Statement::ObjectDeclaration(decl) => {
                self.compile_object_declaration_statement(decl)?
            }
            Statement::MemberAssignment(assign) => self.member_assignment(assign)?,
            // call the fn from "./statements/assignment.rs";
            Statement::Assignment(assign) => self.assignment_statement(assign)?,
            Statement::If(if_stmt) => self.compile_if_statement(if_stmt)?,
            Statement::While(while_stmt) => {}
            Statement::Loop(loop_stmt) => {
                let loop_start = self.chunk.code.len();
                let span = loop_stmt.span;

                self.begin_scope();
                self.break_points.push(Vec::new());
                for s in loop_stmt.body {
                    self.compile_statement(s)?;
                }
                self.end_scope(span);

                self.chunk.write_byte(Opcode::Jump as u8, span);
                self.chunk.write_u16(loop_start as u16, span); // Jump back to the beginning of the loop

                if let Some(points) = self.break_points.pop() {
                    for point in points {
                        self.patch_jump(point);
                    }
                }
            }

            Statement::Expression(expr) => {
                // get before moving
                let span = expr.span();
                self.compile_expression(expr)?;
                // expression used as a statement has its value discarded
                // pop it to keep the stack clean
                self.chunk.write_byte(Opcode::Pop as u8, span);
            }
            Statement::Break(bs) => {
                if self.break_points.is_empty() {
                    return Err(CompilerError::BreakOutsideLoop {
                        span: bs.span,
                        src: self.named_source.clone(),
                    });
                }
                let break_jump_location = self.emit_jump(Opcode::Jump, bs.span);
                self.break_points
                    .last_mut()
                    .unwrap()
                    .push(break_jump_location);
            }
            Statement::Return(ret) => {
                let span = ret.span;
                if let Some(v) = ret.value {
                    // e// println! (
                    //     "Before compiling return expression. Current locals: {locals:?}",
                    //     locals = self.locals
                    // );
                    self.compile_expression(v)?;
                    // e// println! (
                    //     "After compiling return expression. Current locals: {locals:?}",
                    //     locals = self.locals
                    // );
                } else {
                    let null_idx = self.chunk.add_constant(Value::Null);
                    self.emit_constant(null_idx, span);
                }
                self.chunk.write_byte(Opcode::Return as u8, span);
            }
        }
        Ok(())
    }
}
