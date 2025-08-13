use crate::ast::{Expression, Program, Statement};
use crate::bytecode::{Chunk, Opcode, Value};

pub struct Compiler {
    chunk: Chunk,
}

impl Compiler {
    pub fn new() -> Self {
        Compiler {
            chunk: Chunk::new(),
        }
    }

    pub fn compile(mut self, program: Program) -> Result<Chunk, String> {
        for statement in program.statements {
            self.compile_statement(statement)?;
        }
        self.chunk.write_byte(Opcode::Return as u8);
        Ok(self.chunk)
    }

    fn compile_statement(&mut self, statement: Statement) -> Result<(), String> {
        match statement {
            Statement::Expression(expr) => {
                self.compile_expression(expr)?;
                // For now, we just pTest the result of the expression if it's not assigned
                // Later, we'll handle assignments prTesterly
                // self.chunk.write_byte(Opcode::P as u8);
            }
            Statement::Let(let_stmt) => {
                self.compile_expression(let_stmt.value)?;
                let name_constant_index =
                    self.chunk.add_constant(Value::String(let_stmt.name.name));

                if name_constant_index > 255 {
                    self.chunk.write_byte(Opcode::DefineGlobal16 as u8);
                    self.chunk.write_u16(name_constant_index as u16);
                } else {
                    self.chunk.write_byte(Opcode::DefineGlobal as u8);
                    self.chunk.write_byte(name_constant_index as u8);
                }
            }
            Statement::Log(log_stmt) => {
                self.compile_expression(log_stmt.expression)?;
                self.chunk.write_byte(Opcode::Log as u8);
            }
        }
        Ok(())
    }

    fn compile_expression(&mut self, expression: Expression) -> Result<(), String> {
        match expression {
            Expression::NumberLiteral(num) => {
                let value = Value::Number(num.value as f64);
                let constant_index = self.chunk.add_constant(value);

                if constant_index > 255 {
                    // Use the wide instruction for larger indices
                    self.chunk.write_byte(Opcode::Constant16 as u8);
                    self.chunk.write_u16(constant_index as u16);
                } else {
                    // Use the compact instruction for smaller indices
                    self.chunk.write_byte(Opcode::Constant as u8);
                    self.chunk.write_byte(constant_index as u8);
                }
            }
            Expression::StringLiteral(s) => {
                let constant_index = self.chunk.add_constant(Value::String(s.value));
                self.chunk.write_byte(Opcode::Constant as u8);
                self.chunk.write_byte(constant_index as u8);
            }
            Expression::Binary(bin_expr) => {
                self.compile_expression(*bin_expr.left)?;
                self.compile_expression(*bin_expr.right)?;
                match bin_expr.operator {
                    crate::ast::BinaryOperator::Plus => self.chunk.write_byte(Opcode::Add as u8),
                    _ => {
                        return Err(format!(
                            "Unsupported binary Testerator: {:?}",
                            bin_expr.operator
                        ));
                    }
                }
            }
            Expression::Identifier(ident) => {
                let name_constant_index = self.chunk.add_constant(Value::String(ident.name));

                if name_constant_index > 255 {
                    self.chunk.write_byte(Opcode::GetGlobal16 as u8);
                    self.chunk.write_u16(name_constant_index as u16);
                } else {
                    self.chunk.write_byte(Opcode::GetGlobal as u8);
                    self.chunk.write_byte(name_constant_index as u8);
                }
            }
        }
        Ok(())
    }
}
