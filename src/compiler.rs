use crate::ast::*;
use crate::bytecode::{Chunk, Opcode, PrimitiveValue};
use miette::{Diagnostic, NamedSource, SourceSpan};
use std::collections::HashMap;
use thiserror::Error;

// Error definitions remain the same...
#[derive(Error, Debug, Diagnostic)]
#[error("Compilation error")]
#[diagnostic(code(paper::compiler::error))]
pub enum CompilerError {
    #[error("Variable '{name}' is already declared in this scope.")]
    #[diagnostic(help("Variables cannot be redefined in the same scope. Shadowing is allowed."))]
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
    },
}

/// Represents a variable in a local scope.
#[derive(Clone)]
struct Local {
    /// The name of the variable.
    name: String,
    /// The scope depth at which the variable was declared.
    depth: usize,
    /// Is the variable mutable?
    mutable: bool,
}

/// Describes where a symbol was found.
enum SymbolLocation {
    Global,
    Local(usize), // The stack slot for the local variable.
}

pub struct Compiler<'a> {
    pub chunk: Chunk,
    pub break_points: Vec<Vec<usize>>,
    globals: HashMap<String, bool>, // We only need to know if it's mutable.
    locals: Vec<Local>,
    scope_depth: usize,
    source: &'a str,
    file_name: &'a str,
}

impl<'a> Compiler<'a> {
    pub fn new(source: &'a str, file_name: &'a str) -> Self {
        Self {
            chunk: Chunk::new(),
            break_points: vec![],
            globals: HashMap::new(),
            locals: Vec::new(),
            scope_depth: 0,
            source,
            file_name,
        }
    }

    pub fn compile(mut self, program: Program) -> miette::Result<Chunk, CompilerError> {
        for stmt in program.statements {
            self.compile_statement(stmt)?;
        }
        self.chunk.write_byte(Opcode::Return as u8);
        Ok(self.chunk)
    }

    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn end_scope(&mut self) {
        self.scope_depth -= 1;
        // Pop all local variables that are now out of scope.
        while !self.locals.is_empty() && self.locals.last().unwrap().depth > self.scope_depth {
            self.chunk.write_byte(Opcode::Pop as u8);
            self.locals.pop();
        }
    }

    /// Finds a symbol by searching scopes from the inside out.
    fn resolve_symbol(&self, name: &str) -> Option<(SymbolLocation, bool)> {
        // Returns (Location, is_mutable)
        // Search locals first (backwards to find the innermost declaration).
        if let Some((slot, local)) = self
            .locals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, l)| l.name == name)
        {
            return Some((SymbolLocation::Local(slot), local.mutable));
        }

        // If not found in locals, check globals.
        if let Some(is_mutable) = self.globals.get(name) {
            return Some((SymbolLocation::Global, *is_mutable));
        }

        None
    }

    fn compile_statement(&mut self, statement: Statement) -> miette::Result<(), CompilerError> {
        match statement {
            Statement::Block(block_stmt) => {
                self.begin_scope();
                for s in block_stmt.statements {
                    self.compile_statement(s)?;
                }
                self.end_scope();
            }
            Statement::Let(ls) => {
                self.compile_expression(ls.value)?;

                if self.scope_depth > 0 {
                    // --- LOCAL VARIABLE ---
                    // Check if already declared in the *current* scope.
                    if let Some(local) = self
                        .locals
                        .iter()
                        .rev()
                        .find(|l| l.depth == self.scope_depth && l.name == ls.name.name)
                    {
                        return Err(CompilerError::VariableAlreadyDeclared {
                            name: local.name.clone(),
                            span: ls.name.span,
                            src: NamedSource::new(self.file_name, self.source.to_string()),
                        });
                    }

                    self.locals.push(Local {
                        name: ls.name.name,
                        depth: self.scope_depth,
                        mutable: ls.mutable,
                    });
                    // The value is already on the stack, so we do nothing else.
                } else {
                    // --- GLOBAL VARIABLE ---
                    let name = ls.name.name;
                    if self.globals.contains_key(&name) {
                        return Err(CompilerError::VariableAlreadyDeclared {
                            name: name.clone(),
                            span: ls.name.span,
                            src: NamedSource::new(self.file_name, self.source.to_string()),
                        });
                    }
                    self.globals.insert(name.clone(), ls.mutable);
                    let idx = self.chunk.add_constant(PrimitiveValue::String(name));
                    if idx > 255 {
                        self.chunk.write_byte(Opcode::DefineGlobal16 as u8);
                        self.chunk.write_u16(idx as u16);
                    } else {
                        self.chunk.write_byte(Opcode::DefineGlobal as u8);
                        self.chunk.write_byte(idx as u8);
                    }
                }
            }
            Statement::Assignment(assign) => {
                let (location, is_mutable) =
                    self.resolve_symbol(&assign.name.name).ok_or_else(|| {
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
                        // Get current value
                        match location {
                            SymbolLocation::Local(slot) => {
                                if slot > 255 {
                                    self.chunk.write_byte(Opcode::GetLocal16 as u8);
                                    self.chunk.write_u16(slot as u16);
                                } else {
                                    self.chunk.write_byte(Opcode::GetLocal as u8);
                                    self.chunk.write_byte(slot as u8);
                                }
                            }
                            SymbolLocation::Global => {
                                let name_idx = self
                                    .chunk
                                    .add_constant(PrimitiveValue::String(assign.name.name.clone()));
                                if name_idx > 255 {
                                    self.chunk.write_byte(Opcode::GetGlobal16 as u8);
                                    self.chunk.write_u16(name_idx as u16);
                                } else {
                                    self.chunk.write_byte(Opcode::GetGlobal as u8);
                                    self.chunk.write_byte(name_idx as u8);
                                }
                            }
                        }
                        // Compile RHS value and add
                        self.compile_expression(assign.value)?;
                        self.chunk.write_byte(Opcode::Add as u8);
                    }
                }

                // Set the final value
                match location {
                    SymbolLocation::Local(slot) => {
                        if slot > 255 {
                            self.chunk.write_byte(Opcode::SetLocal16 as u8);
                            self.chunk.write_u16(slot as u16);
                        } else {
                            self.chunk.write_byte(Opcode::SetLocal as u8);
                            self.chunk.write_byte(slot as u8);
                        }
                    }
                    SymbolLocation::Global => {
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
                self.compile_expression(if_stmt.condition)?;
                self.chunk.write_byte(Opcode::JumpIfFalse as u8);
                let then_jump = self.chunk.code.len();
                self.chunk.write_u16(0);

                // Compile then branch in a new scope
                self.begin_scope();
                for s in if_stmt.then_branch {
                    self.compile_statement(s)?;
                }
                self.end_scope();

                let else_jump = self.chunk.code.len();
                if if_stmt.else_branch.is_some() {
                    self.chunk.write_byte(Opcode::Jump as u8);
                    self.chunk.write_u16(0);
                }

                let after_then = self.chunk.code.len() as u16;
                self.chunk.code[then_jump] = (after_then >> 8) as u8;
                self.chunk.code[then_jump + 1] = (after_then & 0xFF) as u8;

                if let Some(else_branch) = if_stmt.else_branch {
                    // Compile else branch in a new scope
                    self.begin_scope();
                    for s in else_branch {
                        self.compile_statement(s)?;
                    }
                    self.end_scope();

                    let after_else = self.chunk.code.len() as u16;
                    self.chunk.code[else_jump] = (after_else >> 8) as u8;
                    self.chunk.code[else_jump + 1] = (after_else & 0xFF) as u8;
                }
            }
            Statement::While(while_stmt) => {
                let loop_start = self.chunk.code.len();
                self.compile_expression(while_stmt.condition)?;
                self.chunk.write_byte(Opcode::JumpIfFalse as u8);
                let exit_jump = self.chunk.code.len();
                self.chunk.write_u16(0);

                // Compile body in a new scope
                self.begin_scope();
                self.break_points.push(Vec::new());
                for s in while_stmt.body {
                    self.compile_statement(s)?;
                }
                self.end_scope();

                self.chunk.write_byte(Opcode::Jump as u8);
                self.chunk.write_u16(loop_start as u16);

                let after_loop = self.chunk.code.len() as u16;
                self.chunk.code[exit_jump] = (after_loop >> 8) as u8;
                self.chunk.code[exit_jump + 1] = (after_loop & 0xFF) as u8;

                if let Some(points) = self.break_points.pop() {
                    for point in points {
                        self.chunk.code[point] = (after_loop >> 8) as u8;
                        self.chunk.code[point + 1] = (after_loop & 0xFF) as u8;
                    }
                }
            }
            Statement::Loop(loop_stmt) => {
                let loop_start = self.chunk.code.len();

                self.begin_scope();
                self.break_points.push(Vec::new());
                for s in loop_stmt.body {
                    self.compile_statement(s)?;
                }
                self.end_scope();

                self.chunk.write_byte(Opcode::Jump as u8);
                self.chunk.write_u16(loop_start as u16);

                let after_loop = self.chunk.code.len();
                if let Some(points) = self.break_points.pop() {
                    for point in points {
                        self.chunk.code[point] = (after_loop >> 8) as u8;
                        self.chunk.code[point + 1] = (after_loop & 0xFF) as u8;
                    }
                }
            }

            // Unchanged statements...
            Statement::Expression(expr) => {
                self.compile_expression(expr)?;
            }
            Statement::Break(bs) => {
                if self.break_points.is_empty() {
                    return Err(CompilerError::BreakOutsideLoop {
                        span: bs.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }
                self.chunk.write_byte(Opcode::Jump as u8);
                let break_jump_location = self.chunk.code.len();
                self.break_points
                    .last_mut()
                    .unwrap()
                    .push(break_jump_location);
                self.chunk.write_u16(0);
            }
            Statement::Return(ret) => {
                if let Some(v) = ret.value {
                    self.compile_expression(v)?;
                } else { /* ... null constant logic ... */
                }
                self.chunk.write_byte(Opcode::Return as u8);
            } // Statement::Log(log_stmt) => {
              //     self.compile_expression(log_stmt.expression)?;
              //     self.chunk.write_byte(Opcode::Log as u8);
              // }
        }
        Ok(())
    }

    fn compile_expression(&mut self, expression: Expression) -> miette::Result<(), CompilerError> {
        match expression {
            Expression::Identifier(id) => {
                let (location, _) = self.resolve_symbol(&id.name).ok_or_else(|| {
                    CompilerError::UndefinedVariable {
                        name: id.name.clone(),
                        span: id.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    }
                })?;

                match location {
                    SymbolLocation::Local(slot) => {
                        if slot > 255 {
                            self.chunk.write_byte(Opcode::GetLocal16 as u8);
                            self.chunk.write_u16(slot as u16);
                        } else {
                            self.chunk.write_byte(Opcode::GetLocal as u8);
                            self.chunk.write_byte(slot as u8);
                        }
                    }
                    SymbolLocation::Global => {
                        let name_idx = self.chunk.add_constant(PrimitiveValue::String(id.name));
                        if name_idx > 255 {
                            self.chunk.write_byte(Opcode::GetGlobal16 as u8);
                            self.chunk.write_u16(name_idx as u16);
                        } else {
                            self.chunk.write_byte(Opcode::GetGlobal as u8);
                            self.chunk.write_byte(name_idx as u8);
                        }
                    }
                }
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
            Expression::Grouped(g) => {
                self.compile_expression(*g.expression)?;
            }
            Expression::Binary(b) => {
                self.compile_expression(*b.left)?;
                self.compile_expression(*b.right)?;
                match b.operator {
                    BinaryOperator::Plus => self.chunk.write_byte(Opcode::Add as u8),
                    BinaryOperator::EqEq => self.chunk.write_byte(Opcode::Equal as u8),
                    // ... other binary operators
                    _ => {}
                }
            }
            Expression::NumberLiteral(n) => {
                // MODIFIED: The 'as f64' cast is removed because n.value is already f64.
                let idx = self.chunk.add_constant(PrimitiveValue::Number(n.value));
                if idx > 255 {
                    self.chunk.write_byte(Opcode::Constant16 as u8);
                    self.chunk.write_u16(idx as u16);
                } else {
                    self.chunk.write_byte(Opcode::Constant as u8);
                    self.chunk.write_byte(idx as u8);
                }
            }
            Expression::FunctionCall(fc) => {
                // Check if the callee is the special 'log' identifier
                if let Expression::Identifier(Identifier { ref name, .. }) = *fc.callee {
                    if name == "log" {
                        // NEW LOGIC: Compile all arguments for the log call
                        if fc.arguments.is_empty() {
                            // You might want an error for log() with no arguments
                            // Or just print a newline. For now, let's require a format string.
                            return Err(CompilerError::InvalidArgumentCount {
                                name: name.clone(),
                                expected: 1, // At least 1 for the format string
                                got: 0,
                                span: fc.span,
                                src: NamedSource::new(self.file_name, self.source.to_string()),
                            });
                        }

                        // Compile every argument expression from left to right.
                        // They will end up on the stack in that order.
                        for arg in &fc.arguments {
                            self.compile_expression(arg.clone())?;
                        }

                        // Emit the Log opcode, followed by the number of arguments as a byte.
                        self.chunk.write_byte(Opcode::Log as u8);
                        self.chunk.write_byte(fc.arguments.len() as u8);

                        return Ok(());
                    }
                }

                // Fallback for all other function calls
                if let Expression::Identifier(callee_ident) = *fc.callee {
                    return Err(CompilerError::UnsupportedFunction {
                        name: callee_ident.name,
                        span: fc.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                } else {
                    return Err(CompilerError::UnsupportedFunction {
                        name: "complex expression".to_string(),
                        span: fc.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }
            }
        }
        Ok(())
    }
}
