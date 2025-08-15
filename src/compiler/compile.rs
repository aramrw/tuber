use crate::ast::*;
use crate::bytecode::{Chunk, Opcode, PrimitiveValue};
use miette::{Diagnostic, NamedSource, SourceSpan};
use std::collections::HashMap;
use thiserror::Error;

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

    #[error("Call to undefined function '{name}'")]
    #[diagnostic(help("make sure function is defined or in scope"))]
    UndefinedFunction {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("function is not in scope")]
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
        #[label("not in scope")]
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
pub struct Local {
    /// The name of the variable.
    name: String,
    /// The scope depth at which the variable was declared.
    depth: Option<usize>,
    /// Is the variable mutable?
    mutable: bool,
}

/// Describes where a symbol was found.
#[derive(Clone, Copy, Debug)]
pub enum SymbolLocation {
    Global,
    Local(usize), // The stack slot for the local variable.
}

pub struct Compiler<'a> {
    pub chunk: Chunk,
    pub break_points: Vec<Vec<usize>>,
    pub globals: HashMap<String, bool>, // We only need to know if it's mutable.
    pub locals: Vec<Local>,
    pub scope_depth: usize,
    pub source: &'a str,
    pub file_name: &'a str,
    pub last_span: SourceSpan,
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
            last_span: (0, 0).into(),
        }
    }

    pub fn compile(
        mut self,
        program: Program,
    ) -> miette::Result<crate::bytecode::Function, CompilerError> {
        let statements_to_compile = if program.statements.len() == 1 {
            if let Statement::Function(func) = &program.statements[0] {
                if func.name.name == "main" {
                    &func.body
                } else {
                    &program.statements
                }
            } else {
                &program.statements
            }
        } else {
            &program.statements
        };

        for stmt in statements_to_compile {
            self.last_span = stmt.span();
            self.compile_statement(stmt.clone())?;
        }
        self.chunk.write_byte(Opcode::Return as u8, self.last_span);
        let main_script = crate::bytecode::Function {
            name: "<script>".to_string(),
            arity: 0,
            chunk: self.chunk,
        };
        Ok(main_script)
    }

    fn add_local(
        &mut self,
        name: String,
        span: SourceSpan,
        mutable: bool,
    ) -> miette::Result<(), CompilerError> {
        if let Some(local) =
            self.locals.iter().rev().find(|l| {
                l.depth.is_some() && l.depth.unwrap() == self.scope_depth && l.name == name
            })
        {
            return Err(CompilerError::VariableAlreadyDeclared {
                name: local.name.clone(),
                span,
                src: NamedSource::new(self.file_name, self.source.to_string()),
            });
        }

        self.locals.push(Local {
            name,
            depth: None, // Mark as uninitialized for now
            mutable,
        });
        Ok(())
    }

    

    fn compile_function_statement(
        &mut self,
        func: FunctionDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
        let mut func_compiler = Compiler::new(self.source, self.file_name);
        func_compiler.globals = self.globals.clone();
        func_compiler.begin_scope();

        for p in &func.parameters {
            func_compiler.add_local(p.name.clone(), p.span, false)?;
        }

        for stmt in func.body {
            func_compiler.last_span = stmt.span();
            func_compiler.compile_statement(stmt)?;
        }

        // Implicit return null
        let func_span = func.span;
        let null_const_idx = func_compiler.chunk.add_constant(PrimitiveValue::Null);
        func_compiler
            .chunk
            .write_byte(Opcode::Constant as u8, func_span);
        func_compiler
            .chunk
            .write_byte(null_const_idx as u8, func_span);
        func_compiler
            .chunk
            .write_byte(Opcode::Return as u8, func_span);

        let compiled_fn = crate::bytecode::Function {
            name: func.name.name.clone(),
            arity: func.parameters.len(),
            chunk: func_compiler.chunk,
        };

        let const_idx = self
            .chunk
            .add_constant(PrimitiveValue::Function(Box::new(compiled_fn)));
        self.emit_constant(const_idx, func.name.span);
        self.define_variable(&func.name, false);
        Ok(())
    }

    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn end_scope(&mut self, span: SourceSpan) {
        self.scope_depth -= 1;
        // Pop all local variables that are now out of scope.
        while !self.locals.is_empty() && self.locals.last().unwrap().depth > self.scope_depth.into()
        {
            self.chunk.write_byte(Opcode::Pop as u8, span);
            self.locals.pop();
        }
    }

    /// Finds a symbol by searching scopes from the inside out.
    pub fn resolve_symbol(&self, name: &str) -> Option<(SymbolLocation, bool)> {
        // Returns (Location, is_mutable)
        // Search locals first (backwards to find the innermost declaration).
        if let Some((slot, local)) = self
            .locals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, l)| l.name == name)
        {
            // If the variable is found but has no depth, it's being used in its own initializer.
            // We treat it as not found, which will trigger an UndefinedVariable error.
            if local.depth.is_none() {
                return None;
            }
            return Some((SymbolLocation::Local(slot), local.mutable));
        }

        // If not found in locals, check globals.
        if let Some(is_mutable) = self.globals.get(name) {
            return Some((SymbolLocation::Global, *is_mutable));
        }

        None
    }

    fn compile_statement(&mut self, statement: Statement) -> miette::Result<(), CompilerError> {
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
            Statement::Let(ls) => {
                if self.scope_depth > 0 {
                    self.add_local(ls.name.name.clone(), ls.name.span, ls.mutable)?;
                } else if !self.globals.contains_key(&ls.name.name) {
                    self.globals.insert(ls.name.name.clone(), ls.mutable);
                } else {
                    return Err(CompilerError::VariableAlreadyDeclared {
                        name: ls.name.name.clone(),
                        span: ls.name.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }

                self.compile_expression(ls.value)?;
                self.define_variable(&ls.name, ls.mutable);
            }
            // call the fn from "./statements/assignment.rs";
            Statement::Assignment(assign) => self.assignment_statement(assign)?,
            Statement::If(if_stmt) => {
                let span = if_stmt.span;
                self.compile_expression(if_stmt.condition)?;
                self.chunk.write_byte(Opcode::JumpIfFalse as u8, span);
                let then_jump = self.chunk.code.len();
                self.chunk.write_u16(0, span);

                // Compile then branch in a new scope
                self.begin_scope();
                for s in if_stmt.then_branch {
                    self.compile_statement(s)?;
                }
                self.end_scope(span);

                let else_jump = self.chunk.code.len();
                if if_stmt.else_branch.is_some() {
                    self.chunk.write_byte(Opcode::Jump as u8, span);
                    self.chunk.write_u16(0, span);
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
                    self.end_scope(span);

                    let after_else = self.chunk.code.len() as u16;
                    self.chunk.code[else_jump] = (after_else >> 8) as u8;
                    self.chunk.code[else_jump + 1] = (after_else & 0xFF) as u8;
                }
            }
            Statement::While(while_stmt) => {
                let loop_start = self.chunk.code.len();
                let span = while_stmt.span;
                self.compile_expression(while_stmt.condition)?;
                self.chunk.write_byte(Opcode::JumpIfFalse as u8, span);
                let exit_jump = self.chunk.code.len();
                self.chunk.write_u16(0, span);

                // Compile body in a new scope
                self.begin_scope();
                self.break_points.push(Vec::new());
                for s in while_stmt.body {
                    self.compile_statement(s)?;
                }
                self.end_scope(span);

                self.chunk.write_byte(Opcode::Jump as u8, span);
                self.chunk.write_u16(loop_start as u16, span);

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
                let span = loop_stmt.span;

                self.begin_scope();
                self.break_points.push(Vec::new());
                for s in loop_stmt.body {
                    self.compile_statement(s)?;
                }
                self.end_scope(span);

                self.chunk.write_byte(Opcode::Jump as u8, span);
                self.chunk.write_u16(loop_start as u16, span);

                let after_loop = self.chunk.code.len();
                if let Some(points) = self.break_points.pop() {
                    for point in points {
                        self.chunk.code[point] = (after_loop >> 8) as u8;
                        self.chunk.code[point + 1] = (after_loop & 0xFF) as u8;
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
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    });
                }
                self.chunk.write_byte(Opcode::Jump as u8, bs.span);
                let break_jump_location = self.chunk.code.len();
                self.break_points
                    .last_mut()
                    .unwrap()
                    .push(break_jump_location);
                self.chunk.write_u16(0, bs.span);
            }
            Statement::Return(ret) => {
                let span = ret.span;
                if let Some(v) = ret.value {
                    self.compile_expression(v)?;
                } else {
                    let null_idx = self.chunk.add_constant(PrimitiveValue::Null);
                    self.emit_constant(null_idx, span);
                }
                self.chunk.write_byte(Opcode::Return as u8, span);
            }
        }
        Ok(())
    }

    fn mark_local_initialized(&mut self, name: &str) {
        if let Some(local) = self.locals.iter_mut().rev().find(|l| l.name == name) {
            local.depth = Some(self.scope_depth);
        }
    }

    fn define_variable(&mut self, name: &Identifier, _mutable: bool) {
        // If we're in a local scope, the variable was already added
        // to the locals vector (as uninitialized). Now we just mark
        // it as initialized. The value is already on the stack.
        if self.scope_depth > 0 {
            self.mark_local_initialized(name.name.as_str());
            return;
        }

        // It's a global variable.
        let idx = self
            .chunk
            .add_constant(PrimitiveValue::String(name.name.clone()));
        if idx > 255 {
            self.chunk
                .write_byte(Opcode::DefineGlobal16 as u8, name.span);
            self.chunk.write_u16(idx as u16, name.span);
        } else {
            self.chunk.write_byte(Opcode::DefineGlobal as u8, name.span);
            self.chunk.write_byte(idx as u8, name.span);
        }
    }

    pub fn emit_get_op_for_location(
        &mut self,
        location: SymbolLocation,
        name: &str,
        span: SourceSpan,
    ) {
        match location {
            SymbolLocation::Local(slot) => {
                if slot > 255 {
                    self.chunk.write_byte(Opcode::GetLocal16 as u8, span);
                    self.chunk.write_u16(slot as u16, span);
                } else {
                    self.chunk.write_byte(Opcode::GetLocal as u8, span);
                    self.chunk.write_byte(slot as u8, span);
                }
            }
            SymbolLocation::Global => {
                let name_idx = self
                    .chunk
                    .add_constant(PrimitiveValue::String(name.to_string()));
                if name_idx > 255 {
                    self.chunk.write_byte(Opcode::GetGlobal16 as u8, span);
                    self.chunk.write_u16(name_idx as u16, span);
                } else {
                    self.chunk.write_byte(Opcode::GetGlobal as u8, span);
                    self.chunk.write_byte(name_idx as u8, span);
                }
            }
        }
    }

    pub fn emit_set_op_for_location(
        &mut self,
        location: SymbolLocation,
        name: String,
        span: SourceSpan,
    ) {
        match location {
            SymbolLocation::Local(slot) => {
                if slot > 255 {
                    self.chunk.write_byte(Opcode::SetLocal16 as u8, span);
                    self.chunk.write_u16(slot as u16, span);
                } else {
                    self.chunk.write_byte(Opcode::SetLocal as u8, span);
                    self.chunk.write_byte(slot as u8, span);
                }
            }
            SymbolLocation::Global => {
                let name_idx = self.chunk.add_constant(PrimitiveValue::String(name));
                if name_idx > 255 {
                    self.chunk.write_byte(Opcode::SetGlobal16 as u8, span);
                    self.chunk.write_u16(name_idx as u16, span);
                } else {
                    self.chunk.write_byte(Opcode::SetGlobal as u8, span);
                    self.chunk.write_byte(name_idx as u8, span);
                }
            }
        }
    }

    pub fn compile_expression(
        &mut self,
        expression: Expression,
    ) -> miette::Result<(), CompilerError> {
        let span = expression.span();
        self.last_span = span;
        match expression {
            Expression::Index(index_expr) => {
                // First, compile the expression being indexed (e.g., the array or string)
                self.compile_expression(*index_expr.callee)?;
                // Next, compile the index value itself
                self.compile_expression(*index_expr.index)?;
                // Finally, emit the opcode to perform the lookup
                self.chunk.write_byte(Opcode::Index as u8, index_expr.span);
            }
            Expression::Identifier(id) => {
                let (location, _) = self.resolve_symbol(&id.name).ok_or_else(|| {
                    CompilerError::UndefinedVariable {
                        name: id.name.clone(),
                        span: id.span,
                        src: NamedSource::new(self.file_name, self.source.to_string()),
                    }
                })?;

                self.emit_get_op_for_location(location, &id.name, id.span);
            }
            Expression::Unary(unary) => {
                // First, compile the expression on the right.
                // This leaves its value on the stack.
                self.compile_expression(*unary.right)?;

                // Then, emit the opcode that will operate on that value.
                match unary.operator {
                    UnaryOperator::Not => self.chunk.write_byte(Opcode::Not as u8, unary.span),
                    UnaryOperator::Negate => {
                        self.chunk.write_byte(Opcode::Negate as u8, unary.span)
                    }
                }
            }
            Expression::BoolLiteral(b) => {
                let idx = self.chunk.add_constant(PrimitiveValue::Bool(b.value));
                self.emit_constant(idx, b.span);
            }

            Expression::StringLiteral(s) => {
                let idx = self.chunk.add_constant(PrimitiveValue::String(s.value));
                self.emit_constant(idx, s.span);
            }
            Expression::Grouped(g) => {
                self.compile_expression(*g.expression)?;
            }
            Expression::Binary(b) => {
                let op_span = b.span;
                self.compile_expression(*b.left)?;
                self.compile_expression(*b.right)?;
                match b.operator {
                    BinaryOperator::Plus => self.chunk.write_byte(Opcode::Add as u8, op_span),
                    BinaryOperator::EqEq => self.chunk.write_byte(Opcode::Equal as u8, op_span),
                    BinaryOperator::BangEq => {
                        self.chunk.write_byte(Opcode::NotEqual as u8, op_span)
                    }
                    BinaryOperator::Lt => self.chunk.write_byte(Opcode::Less as u8, op_span),
                    BinaryOperator::Gt => self.chunk.write_byte(Opcode::Greater as u8, op_span),
                    BinaryOperator::Geq => self.chunk.write_byte(Opcode::Geq as u8, op_span),
                }
            }
            Expression::NumberLiteral(n) => {
                let idx = self.chunk.add_constant(PrimitiveValue::Number(n.value));
                self.emit_constant(idx, n.span);
            }
            Expression::FunctionCall(function_call_expression) => {
                self.function_call_expression_branch(function_call_expression)?;
            }
        }
        Ok(())
    }

    pub fn emit_constant(&mut self, idx: usize, span: SourceSpan) {
        if idx > 255 {
            self.chunk.write_byte(Opcode::Constant16 as u8, span);
            self.chunk.write_u16(idx as u16, span);
        } else {
            self.chunk.write_byte(Opcode::Constant as u8, span);
            self.chunk.write_byte(idx as u8, span);
        }
    }
}
