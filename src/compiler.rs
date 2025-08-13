use crate::ast::{Program, Statement, Expression};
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
        self.chunk.write_byte(Opcode::OpReturn as u8);
        Ok(self.chunk)
    }

    fn compile_statement(&mut self, statement: Statement) -> Result<(), String> {
        match statement {
            Statement::Expression(expr) => {
                self.compile_expression(expr)?;
                // For now, we just pop the result of the expression if it's not assigned
                // Later, we'll handle assignments properly
                // self.chunk.write_byte(Opcode::OpPop as u8);
            },
            Statement::Let(let_stmt) => {
                // For now, just compile the value, we'll handle variable storage later
                self.compile_expression(let_stmt.value)?;
            }
        }
        Ok(())
    }

    fn compile_expression(&mut self, expression: Expression) -> Result<(), String> {
        match expression {
            Expression::NumberLiteral(num) => {
                let constant_index = self.chunk.add_constant(Value::Number(num.value as f64));
                self.chunk.write_byte(Opcode::OpConstant as u8);
                self.chunk.write_byte(constant_index);
            },
            Expression::StringLiteral(s) => {
                let constant_index = self.chunk.add_constant(Value::String(s.value));
                self.chunk.write_byte(Opcode::OpConstant as u8);
                self.chunk.write_byte(constant_index);
            },
            Expression::Binary(bin_expr) => {
                self.compile_expression(*bin_expr.left)?;
                self.compile_expression(*bin_expr.right)?;
                match bin_expr.operator {
                    crate::ast::BinaryOperator::Plus => self.chunk.write_byte(Opcode::OpAdd as u8),
                    _ => return Err(format!("Unsupported binary operator: {:?}", bin_expr.operator)),
                }
            },
            Expression::Identifier(ident) => {
                return Err(format!("Unsupported expression: Identifier ({})", ident.name));
            },
        }
        Ok(())
    }
}
