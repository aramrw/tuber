use crate::ast::{Expression, Identifier, Program, Statement};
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
            Statement::Return(return_stmt) => {
                if let Some(value) = return_stmt.value {
                    // This part stays the same: compile the return value.
                    self.compile_expression(value)?;
                } else {
                    // This is the new logic for a bare `return;`
                    // 1. Add a `Value::Null` to the constant pool.
                    let constant_index = self.chunk.add_constant(Value::Null);
                    // 2. Emit an instruction to load that constant.
                    //    (We assume the index will be small for now)
                    self.chunk.write_byte(Opcode::Constant as u8);
                    self.chunk.write_byte(constant_index as u8);
                }

                // Finally, emit the actual return instruction.
                self.chunk.write_byte(Opcode::Return as u8);
            }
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
            Statement::Loop(loop_stmt) => {
                // 1. Before compiling the body, record the current position in the bytecode.
                //    This is the address we'll jump back to.
                let loop_start = self.chunk.code.len();

                for statement in loop_stmt.body {
                    self.compile_statement(statement)?;
                }

                // 3. Emit the jump instruction.
                self.chunk.write_byte(Opcode::Jump as u8);

                // 4. Emit the 16-bit address of the loop's start as the operand for Jump.
                //    We cast to u16, assuming a program's bytecode won't exceed 65,535 bytes.
                self.chunk.write_u16(loop_start as u16);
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
            Expression::FunctionCall(call_expr) => {
                // We're treating `log` as a special, "native" function for now.
                // First, check if the thing being called is the `log` identifier.
                if let Expression::Identifier(Identifier { name, .. }) = &*call_expr.callee {
                    if name == "log" {
                        // It's a call to log(). Check that it has exactly one argument.
                        if call_expr.arguments.len() != 1 {
                            return Err("log() expects exactly one argument.".to_string());
                        }

                        // Compile the single argument. This will leave its value on the stack.
                        self.compile_expression(call_expr.arguments[0].clone())?;

                        // Emit the `Log` opcode, which tells the VM to pop the value and print it.
                        self.chunk.write_byte(Opcode::Log as u8);

                        return Ok(());
                    }
                }

                // If the function is not `log`, we don't know how to call it yet.
                return Err("Can only call the built-in 'log' function for now.".to_string());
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
