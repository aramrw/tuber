use crate::ast::*;
use crate::bytecode::{Chunk, Opcode, PrimitiveValue};
use miette::{Diagnostic, NamedSource, SourceSpan};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug, Diagnostic)]
#[error("Compilation error")]
#[diagnostic(code(paper::compiler::error))]
pub enum CompilerError {
    #[error("Variable '{name}' is already declared.")]
    #[diagnostic(help("Variables cannot be redefined in the same scope."))]
    VariableAlreadyDeclared {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("'{name}' is redefined here")]
        span: SourceSpan,
    },

    #[error("Cannot assign to immutable variable '{name}'.")]
    #[diagnostic(help("Declare the variable with `let mut` to make it mutable."))]
    ImmutableVariable {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Attempted to assign to an immutable variable here")]
        span: SourceSpan,
    },

    #[error("Cannot find value '{name}' in this scope.")]
    UndefinedVariable {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Not found in this scope")]
        span: SourceSpan,
    },

    #[error("`break` can only be used inside a loop.")]
    BreakOutsideLoop {
        #[source_code]
        src: NamedSource<String>,
        #[label("This `break` is not inside a `loop` or `while` statement")]
        span: SourceSpan,
    },
    
    #[error("Invalid argument count for function '{name}'.")]
    #[diagnostic(help("Expected {expected} arguments, but got {got}."))]
    InvalidArgumentCount {
        name: String,
        expected: usize,
        got: usize,
        #[source_code]
        src: NamedSource<String>,
        #[label("here")]
        span: SourceSpan,
    },
    
    #[error("Unsupported function call '{name}'.")]
    #[diagnostic(help("Only built-in functions are supported at the moment."))]
    UnsupportedFunction {
         name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("This function is not supported")]
        span: SourceSpan,
    }
}


#[derive(Clone)]
struct Symbol {
    name: String,
    mutable: bool,
}

pub struct Compiler<'a> {
    pub chunk: Chunk,
    pub break_points: Vec<Vec<usize>>,
    symbols: HashMap<String, Symbol>,
    source: &'a str,
    file_name: &'a str,
}

impl<'a> Compiler<'a> {
    pub fn new(source: &'a str, file_name: &'a str) -> Self {
        Self {
            chunk: Chunk::new(),
            break_points: vec![],
            symbols: HashMap::new(),
            source,
            file_name,
        }
    }

    pub fn compile(mut self, program: Program) -> miette::Result<Chunk, CompilerError> {
        for stmt in program.statements {
            self.compile_statement(stmt)?;
        }
        // ensure a final return
        self.chunk.write_byte(Opcode::Return as u8);
        Ok(self.chunk)
    }

    fn compile_statement(&mut self, statement: Statement) -> miette::Result<(), CompilerError> {
        match statement {
            Statement::Let(ls) => {
                if self.symbols.contains_key(&ls.name.name) {
                    return Err(CompilerError::VariableAlreadyDeclared {
                        name: ls.name.name,
                        span: ls.name.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }

                self.compile_expression(ls.value)?;
                let symbol = Symbol {
                    name: ls.name.name.clone(),
                    mutable: ls.mutable,
                };
                self.symbols.insert(ls.name.name.clone(), symbol);

                let idx = self
                    .chunk
                    .add_constant(PrimitiveValue::String(ls.name.name));
                if idx > 255 {
                    self.chunk.write_byte(Opcode::DefineGlobal16 as u8);
                    self.chunk.write_u16(idx as u16);
                } else {
                    self.chunk.write_byte(Opcode::DefineGlobal as u8);
                    self.chunk.write_byte(idx as u8);
                }
            }
            Statement::Break(bs) => {
                if self.break_points.is_empty() {
                    return Err(CompilerError::BreakOutsideLoop {
                        span: bs.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }

                // Emit a jump with a placeholder address
                self.chunk.write_byte(Opcode::Jump as u8);

                // Record the location of the placeholder to be patched later
                let break_jump_location = self.chunk.code.len();
                self.break_points
                    .last_mut()
                    .unwrap()
                    .push(break_jump_location);

                // Write the placeholder address bytes
                self.chunk.write_u16(0);
            }
            Statement::Assignment(assign) => {
                if let Some(symbol) = self.symbols.get(&assign.name.name) {
                    if !symbol.mutable {
                        return Err(CompilerError::ImmutableVariable {
                            name: assign.name.name,
                            span: assign.name.span,
                            src: NamedSource::new(self.file_name, self.source.to_string()),
                        });
                    }
                } else {
                    return Err(CompilerError::UndefinedVariable {
                        name: assign.name.name,
                        span: assign.name.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }

                match assign.operator {
                    AssignmentOperator::Assign => {
                        self.compile_expression(assign.value)?;
                        let name_idx = self
                            .chunk
                            .add_constant(PrimitiveValue::String(assign.name.name));
                        if name_idx > 255 {
                            self.chunk.write_byte(Opcode::SetGlobal16 as u8);
                            self.chunk.write_u16(name_idx as u16);
                        } else {
                            self.chunk.write_byte(Opcode::SetGlobal as u8);
                            self.chunk.write_byte(name_idx as u8);
                        }
                    }
                    AssignmentOperator::PlusAssign => {
                        // compile current value (get global)
                        let ident_expr = Expression::Identifier(assign.name.clone());
                        self.compile_expression(ident_expr)?;
                        // compile rhs
                        self.compile_expression(assign.value)?;
                        // add
                        self.chunk.write_byte(Opcode::Add as u8);
                        // store
                        let name_idx = self
                            .chunk
                            .add_constant(PrimitiveValue::String(assign.name.name));
                        if name_idx > 255 {
                            self.chunk.write_byte(Opcode::SetGlobal16 as u8);
                            self.chunk.write_u16(name_idx as u16);
                        } else {
                            self.chunk.write_byte(Opcode::SetGlobal as u8);
                            self.chunk.write_byte(name_idx as u8);
                        }
                    }
                }
            }

            Statement::If(if_stmt) => {
                // compile condition (push condition)
                self.compile_expression(if_stmt.condition)?;
                // emit JumpIfFalse placeholder
                self.chunk.write_byte(Opcode::JumpIfFalse as u8);
                // placeholder pos is where two bytes for address start
                let placeholder_pos = self.chunk.code.len();
                self.chunk.write_u16(0);

                // compile then branch
                for s in if_stmt.then_branch {
                    self.compile_statement(s)?;
                }

                if let Some(else_branch) = if_stmt.else_branch {
                    // after then, jump over else
                    self.chunk.write_byte(Opcode::Jump as u8);
                    let back_placeholder = self.chunk.code.len();
                    self.chunk.write_u16(0);

                    // patch first placeholder to else start
                    let else_start = self.chunk.code.len() as u16;
                    self.chunk.code[placeholder_pos] = (else_start >> 8) as u8;
                    self.chunk.code[placeholder_pos + 1] = (else_start & 0xFF) as u8;

                    // compile else
                    for s in else_branch {
                        self.compile_statement(s)?;
                    }

                    // patch back placeholder to after else
                    let after_else = self.chunk.code.len() as u16;
                    self.chunk.code[back_placeholder] = (after_else >> 8) as u8;
                    self.chunk.code[back_placeholder + 1] = (after_else & 0xFF) as u8;
                } else {
                    // no else: patch JumpIfFalse to after then branch
                    let after_then = self.chunk.code.len() as u16;
                    self.chunk.code[placeholder_pos] = (after_then >> 8) as u8;
                    self.chunk.code[placeholder_pos + 1] = (after_then & 0xFF) as u8;
                }
            }

            Statement::Expression(expr) => {
                self.compile_expression(expr)?;
            }

            Statement::While(while_stmt) => {
                self.break_points.push(Vec::new()); // Also track breaks for while loops
                // 1. Mark where the loop starts, so we can jump back to it.
                let loop_start = self.chunk.code.len();

                // 2. Compile the condition.
                self.compile_expression(while_stmt.condition)?;

                // 3. Jump out of the loop if the condition is false.
                // We emit a placeholder and will patch the address later.
                self.chunk.write_byte(Opcode::JumpIfFalse as u8);
                let exit_jump_placeholder = self.chunk.code.len();
                self.chunk.write_u16(0);

                // 4. Compile the body of the loop.
                for s in while_stmt.body {
                    self.compile_statement(s)?;
                }

                // 5. At the end of the body, jump back to the start to re-evaluate the condition.
                self.chunk.write_byte(Opcode::Jump as u8);
                self.chunk.write_u16(loop_start as u16);

                // 6. Patch the exit jump to point to the instruction right after the loop.
                let after_loop = self.chunk.code.len();
                self.chunk.code[exit_jump_placeholder] = (after_loop as u16 >> 8) as u8;
                self.chunk.code[exit_jump_placeholder + 1] = ((after_loop & 0xFF)) as u8;
                
                 if let Some(points) = self.break_points.pop() {
                    for point in points {
                        // Patch each break point to jump to `after_loop`
                        self.chunk.code[point] = (after_loop as u16 >> 8) as u8;
                        self.chunk.code[point + 1] = (after_loop as u16 & 0xFF) as u8;
                    }
                }
            }

            // In compile_statement for Statement::Loop
            Statement::Loop(loop_stmt) => {
                self.break_points.push(Vec::new()); // Start tracking breaks for this loop

                let loop_start = self.chunk.code.len();
                for s in loop_stmt.body {
                    self.compile_statement(s)?;
                }
                self.chunk.write_byte(Opcode::Jump as u8);
                self.chunk.write_u16(loop_start as u16);

                // After the loop, this is where `break` should jump to
                let after_loop = self.chunk.code.len();
                if let Some(points) = self.break_points.pop() {
                    for point in points {
                        // Patch each break point to jump to `after_loop`
                        self.chunk.code[point] = (after_loop as u16 >> 8) as u8;
                        self.chunk.code[point + 1] = (after_loop as u16 & 0xFF) as u8;
                    }
                }
            }

            Statement::Return(ret) => {
                if let Some(v) = ret.value {
                    self.compile_expression(v)?;
                } else {
                    let const_idx = self.chunk.add_constant(PrimitiveValue::Null);
                    if const_idx > 255 {
                        self.chunk.write_byte(Opcode::Constant16 as u8);
                        self.chunk.write_u16(const_idx as u16);
                    } else {
                        self.chunk.write_byte(Opcode::Constant as u8);
                        self.chunk.write_byte(const_idx as u8);
                    }
                }
                self.chunk.write_byte(Opcode::Return as u8);
            }

            Statement::Log(log_stmt) => {
                self.compile_expression(log_stmt.expression)?;
                self.chunk.write_byte(Opcode::Log as u8);
            }
        }
        Ok(())
    }

    fn compile_expression(&mut self, expression: Expression) -> miette::Result<(), CompilerError> {
        match expression {
            Expression::NumberLiteral(n) => {
                let idx = self
                    .chunk
                    .add_constant(PrimitiveValue::Number(n.value as f64));
                if idx > 255 {
                    self.chunk.write_byte(Opcode::Constant16 as u8);
                    self.chunk.write_u16(idx as u16);
                } else {
                    self.chunk.write_byte(Opcode::Constant as u8);
                    self.chunk.write_byte(idx as u8);
                }
            }
            Expression::Grouped(g) => {
                // This handles expressions in parentheses like `(5 + 5)`
                self.compile_expression(*g.expression)?;
            }
            Expression::StringLiteral(s) => {
                let idx = self.chunk.add_constant(PrimitiveValue::String(s.value));
                if idx > 255 {
                    self.chunk.write_byte(Opcode::Constant16 as u8);
                    self.chunk.write_u16(idx as u16);
                } else {
                    self.chunk.write_byte(Opcode::Constant as u8);
                    self.chunk.write_byte(idx as u8);
                }
            }

            Expression::Identifier(id) => {
                if !self.symbols.contains_key(&id.name) {
                    return Err(CompilerError::UndefinedVariable {
                        name: id.name,
                        span: id.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }
                let idx = self.chunk.add_constant(PrimitiveValue::String(id.name));
                if idx > 255 {
                    self.chunk.write_byte(Opcode::GetGlobal16 as u8);
                    self.chunk.write_u16(idx as u16);
                } else {
                    self.chunk.write_byte(Opcode::GetGlobal as u8);
                    self.chunk.write_byte(idx as u8);
                }
            }

            Expression::FunctionCall(fc) => {
                // only built-in `log` supported
                if let Expression::Identifier(Identifier { ref name, .. }) = *fc.callee {
                    if name == "log" {
                        if fc.arguments.len() != 1 {
                            return Err(CompilerError::InvalidArgumentCount {
                                name: name.clone(),
                                expected: 1,
                                got: fc.arguments.len(),
                                span: fc.span,
                                src: NamedSource::new(self.file_name, self.source.to_string()),
                            });
                        }
                        self.compile_expression(fc.arguments[0].clone())?;
                        self.chunk.write_byte(Opcode::Log as u8);
                        return Ok(());
                    }
                }
                if let Expression::Identifier(callee_ident) = *fc.callee {
                     return Err(CompilerError::UnsupportedFunction {
                        name: callee_ident.name,
                        span: fc.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                } else {
                    // Fallback for non-identifier callees
                     return Err(CompilerError::UnsupportedFunction {
                        name: "complex expression".to_string(),
                        span: fc.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }
            }

            Expression::Binary(b) => {
                self.compile_expression(*b.left)?;
                self.compile_expression(*b.right)?;
                match b.operator {
                    BinaryOperator::Geq => self.chunk.write_byte(Opcode::Geq as u8),
                    BinaryOperator::Plus => self.chunk.write_byte(Opcode::Add as u8),
                    BinaryOperator::EqEq => self.chunk.write_byte(Opcode::Equal as u8),
                    BinaryOperator::BangEq => self.chunk.write_byte(Opcode::NotEqual as u8),
                    BinaryOperator::Lt => self.chunk.write_byte(Opcode::Less as u8),
                    BinaryOperator::Gt => self.chunk.write_byte(Opcode::Greater as u8),
                }
            }
        }
        Ok(())
    }
}
