use std::sync::Arc;

use crate::bytecode::{Chunk, Opcode, Value};
use crate::heap::Heap;
use crate::vm::RuntimeError;
use crate::{CLI, PlRwLock, ast, bytecode};
use crate::{DebugLvl, ast::*, heap};
use miette::{Diagnostic, NamedSource, SourceSpan};
use rapidhash::fast::RapidHashMap as HashMap;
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

    #[error("No `main` function found.")]
    #[diagnostic(help("Binaries must contain a `fn main()` to serve as the entry point"))]
    MainFunctionNotFound {
        #[source_code]
        src: NamedSource<String>,
        #[label("`main` function not defined by the end of the file")]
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

    #[error("Ambiguous construction for object '{object_name}'.")]
    #[diagnostic(help(
        "Fields with duplicate types. \nYou must name fields for at least the ambiguous fields."
    ))]
    AmbiguousObjectConstruction {
        object_name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Ambiguous arguments provided here")]
        span: SourceSpan,
    },

    #[error("Cannot assign to immutable variable '{name}'.")]
    #[diagnostic(help("Declare the variable with `let mut` to make it mutable."))]
    ImmutableVariable {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Cannot assign to immutable variable '{name}'")]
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

#[derive(Debug, Clone)]
pub struct ObjectDefinition {
    pub name: String,
    // We store fields as a Vec to preserve declaration order.
    // The tuple is (field_name, type_name_as_string)
    pub fields: Vec<(String, String)>,
}

/// Represents a variable in a local scope.
#[derive(Clone, Debug)]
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

#[derive(Debug, Clone, Copy)]
pub enum BuiltinFunction {
    Log,
    TypeOf,
    EnumConstructor,
}

#[derive(Clone, Debug)]
pub struct Global {
    pub mutable: bool,
}

pub struct Compiler<'a> {
    pub chunk: Chunk,
    pub heap: &'a mut Heap,
    pub break_points: Vec<Vec<usize>>,
    pub globals: Arc<PlRwLock<HashMap<String, Global>>>,
    pub locals: Vec<Local>,
    pub scope_depth: usize,
    pub source: &'a str,
    pub file_name: &'a str,
    pub last_span: SourceSpan,
    pub named_source: NamedSource<String>,
    pub builtins: HashMap<String, BuiltinFunction>,
    pub object_definitions: HashMap<String, Arc<ObjectDefinition>>,
}

impl<'a> Compiler<'a> {
    pub fn new(source: &'a str, file_name: &'a str, heap: &'a mut Heap) -> Self {
        let mut builtins = HashMap::default();
        builtins.insert("log".to_string(), BuiltinFunction::Log);
        builtins.insert("typeof".to_string(), BuiltinFunction::TypeOf);

        // e// println! ("Compiler::new called. Initializing builtins: {builtins:?}");

        Self {
            chunk: Chunk::new(),
            break_points: vec![],
            globals: Arc::new(PlRwLock::new(HashMap::default())),
            heap,
            locals: Vec::new(),
            scope_depth: 0,
            source,
            object_definitions: HashMap::default(),
            file_name,
            last_span: (0, 0).into(),
            named_source: NamedSource::new(file_name, source.to_string()),
            builtins,
        }
    }

    /// A simple helper to infer the type name of a literal expression.
    /// This is a simplified form of type checking for constructor validation.
    fn infer_expression_type(&self, expr: &Expression) -> Option<&'static str> {
        match expr {
            Expression::NumLiteral(_) => Some("num"),
            Expression::StringLiteral(_) => Some("string"),
            Expression::BoolLiteral(_) => Some("bool"),
            // We can't know the type of variables or function calls at this stage,
            // so we return None. A full type-checker would handle this.
            _ => None,
        }
    }

    pub fn compile(
        mut self,
        program: Program,
    ) -> miette::Result<bytecode::Function, CompilerError> {
        // Pass 1: Compile all user-written statements as before.
        for stmt in program.statements {
            self.last_span = stmt.span();
            self.compile_statement(stmt.clone())?;
        }

        // After compiling, perform a static check to ensure a 'main' function was declared.
        if !self.globals.read().contains_key("main") {
            return Err(CompilerError::MainFunctionNotFound {
                src: self.named_source.clone(),
                span: self.last_span, // Point to roughly the end of the file.
            });
        }

        // --- NEW: Implicitly call main() at the end of the script ---

        // 1. Get the 'main' function object from globals and push it onto the stack.
        let main_name_obj = crate::heap::Object::String("main".to_string());
        let obj_idx = self.heap.add_object(main_name_obj);
        let name_idx = self.chunk.add_constant(Value::Object(obj_idx));
        self.emit_byte_or_u16_opcode(
            Opcode::GetGlobal,
            Opcode::GetGlobal16,
            name_idx,
            self.last_span, // This instruction doesn't map to source, so use last span.
        );

        // 2. Emit the CALL instruction for a 0-arity function.
        self.chunk.write_byte(Opcode::Call as u8, self.last_span);
        self.chunk.write_byte(0 as u8, self.last_span); // 0 arguments

        // After main() returns, its return value is on the stack. We pop it
        // because the script itself doesn't use it.
        self.chunk.write_byte(Opcode::Pop as u8, self.last_span);

        // 3. Finally, add the return instruction to end the script's execution.
        self.chunk.write_byte(Opcode::Return as u8, self.last_span);

        let main_script = crate::bytecode::Function {
            name: "<script>".to_string(), // The top-level execution context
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
                src: self.named_source.clone(),
            });
        }

        self.locals.push(Local {
            name,
            depth: Some(self.scope_depth), // Locals are initialized immediately
            mutable,
        });
        Ok(())
    }

    fn compile_function_statement(
        &mut self,
        func: FunctionDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
        // --- Stage 1: Register the function in the parent compiler's scope ---
        let name = func.name.name.clone();
        if self.globals.read().contains_key(&name) {
            return Err(CompilerError::VariableAlreadyDeclared {
                name: name,
                span: func.name.span,
                src: self.named_source.clone(),
            });
        }
        self.globals.write().insert(name, Global { mutable: false });

        // --- Stage 2: Create a dedicated compiler instance FOR THE FUNCTION BODY ---
        // This new compiler has its own local scope and bytecode chunk,
        // but it MUST share the heap and other critical context with its parent.
        let mut func_compiler = Compiler {
            chunk: Chunk::new(), // A fresh chunk for the function's bytecode
            // TEMPORARY: Clone the heap.
            // A better long-term solution is a mutable reference.
            heap: self.heap,
            break_points: vec![],          // Function has its own loop context
            globals: self.globals.clone(), // It needs to see all globals
            locals: Vec::new(),            // A fresh, empty list of locals for the new scope
            scope_depth: 0,                // Its scope starts at 0, we will begin a new one.
            source: self.source,
            file_name: self.file_name,
            last_span: func.span,
            named_source: self.named_source.clone(),
            builtins: self.builtins.clone(),
            object_definitions: self.object_definitions.clone(),
        };

        // --- Stage 3: Compile the function body using the new context ---
        func_compiler.begin_scope();

        // Add parameters as the first locals in the function's scope
        for p in &func.parameters {
            func_compiler.add_local(p.name.name.clone(), p.span, false)?;
        }

        // Compile the statements of the body
        for stmt in &func.body {
            func_compiler.compile_statement(stmt.clone())?;
        }

        // End the top-level scope for the function
        func_compiler.end_scope(func.span);

        // --- Stage 4: Finalize the function object ---

        // Add an implicit 'return null' if the function doesn't end with one.
        let null_const_idx = func_compiler.chunk.add_constant(Value::Null);
        func_compiler.emit_constant(null_const_idx, func.span);
        func_compiler
            .chunk
            .write_byte(Opcode::Return as u8, func.span);

        // The heap from the function compiler might have new objects (e.g. strings).
        // We must update the parent compiler's heap to reflect this.
        //self.heap = func_compiler.heap;

        // ^ commented out because the heap is no longer cloned but mutably referenced
        // so this should no longer be required

        let compiled_fn = crate::bytecode::Function {
            name: func.name.name.clone(),
            arity: func.parameters.len(),
            chunk: func_compiler.chunk,
        };

        // Create the heap object in the PARENT compiler
        let function_obj = crate::heap::Object::Function(Box::new(compiled_fn));
        let obj_idx = self.heap.add_object(function_obj);
        let const_idx = self.chunk.add_constant(Value::Object(obj_idx));

        // Emit the code to create the function object and define it as a global variable.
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
        while let Some(local) = self.locals.last() {
            if local.depth.map_or(false, |d| d > self.scope_depth) {
                self.chunk.write_byte(Opcode::Pop as u8, span);
                self.locals.pop();
            } else {
                break; // Stop popping when we reach variables from an outer scope
            }
        }
    }

    /// Finds a symbol by searching scopes from the inside out.
    pub fn resolve_symbol(&self, name: &str) -> Option<(SymbolLocation, bool)> {
        if matches!(CLI.debug_lvl, Some(DebugLvl::Verbose)) {
            println!(
                "[Compiler] Resolving symbol: '{}'\n  - Searching Locals: {:?}",
                name, self.locals
            );
        }

        // Search locals first (backwards to find the innermost declaration).
        if let Some((slot, local)) = self
            .locals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, l)| l.name == name)
        {
            // e// println! (
            //     "Found local symbol: {name} at slot {slot}",
            //     name = name,
            //     slot = slot
            // );
            return Some((SymbolLocation::Local(slot), local.mutable));
        }

        // If not found in locals, check globals.
        if let Some(global) = self.globals.read().get(name) {
            return Some((SymbolLocation::Global, global.mutable));
        }

        None
    }

    fn compile_statement(&mut self, statement: Statement) -> miette::Result<(), CompilerError> {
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
            Statement::Let(ls) => {
                if self.scope_depth > 0 {
                    self.add_local(ls.name.name.clone(), ls.name.span, ls.mutable)?;
                } else if !self.globals.read().contains_key(&ls.name.name) {
                    // It immediately updates its own state
                    self.globals.write().insert(
                        ls.name.name.clone(),
                        Global {
                            mutable: ls.mutable,
                        },
                    );
                } else {
                    return Err(CompilerError::VariableAlreadyDeclared {
                        name: ls.name.name.clone(),
                        span: ls.name.span,
                        src: self.named_source.clone(),
                    });
                }

                self.compile_expression(ls.value)?;
                self.define_variable(&ls.name, ls.mutable);
            }
            Statement::ObjectDeclaration(decl) => {
                // --- NEW LOGIC: Store the object's structure ---
                let mut fields = Vec::with_capacity(decl.fields.len());
                for field in decl.fields {
                    // We assume type is an Identifier for now, which is correct for your AST
                    let Type::Identifier(type_ident) = field.type_annotation;
                    fields.push((field.name.name, type_ident.name));
                }
                let definition = ObjectDefinition {
                    name: decl.name.name.clone(),
                    fields,
                };
                self.object_definitions
                    .insert(decl.name.name.clone(), Arc::new(definition));
                // --- END NEW LOGIC ---

                // Register the class name in the compiler's static globals map.
                // This is crucial for the compiler to find the class during static analysis.
                if self.globals.read().contains_key(&decl.name.name) {
                    return Err(CompilerError::VariableAlreadyDeclared {
                        name: decl.name.name.clone(),
                        span: decl.name.span,
                        src: self.named_source.clone(),
                    });
                }
                self.globals.write().insert(
                    decl.name.name.clone(),
                    Global { mutable: false }, // Classes are immutable bindings.
                );

                // 1. Create a runtime representation of the class.
                let class_obj = heap::Object::Class(heap::ObjectClass {
                    name: decl.name.name.clone(),
                });
                // 2. Add it to the heap and get its index.
                let obj_idx = self.heap.add_object(class_obj);
                // 3. Add that index to the constant pool.
                let const_idx = self.chunk.add_constant(Value::Object(obj_idx));
                // 4. Emit code to load the constant...
                self.emit_constant(const_idx, decl.span);
                // 5. ...and define it as a global variable.
                self.define_variable(&decl.name, false);
            }
            Statement::MemberAssignment(assign) => {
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
                self.chunk.write_byte(const_idx as u8, assign.span); // NOTE: Assuming index fits in one byte for now.

                // 5. Assignment is a statement, so pop the result.
                self.chunk.write_byte(Opcode::Pop as u8, assign.span);
            }
            // call the fn from "./statements/assignment.rs";
            Statement::Assignment(assign) => self.assignment_statement(assign)?,
            Statement::If(if_stmt) => {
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
            }
            Statement::While(while_stmt) => {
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

    fn define_variable(&mut self, name: &Identifier, _mutable: bool) {
        if self.scope_depth > 0 {
            return;
        }

        // --- FIX ---
        let name_obj = heap::Object::String(name.name.clone());
        let obj_idx = self.heap.add_object(name_obj);
        let idx = self.chunk.add_constant(Value::Object(obj_idx));
        self.emit_byte_or_u16_opcode(Opcode::DefineGlobal, Opcode::DefineGlobal16, idx, name.span);
    }

    pub fn emit_get_op_for_location(
        &mut self,
        location: SymbolLocation,
        name: &str,
        span: SourceSpan,
    ) {
        match location {
            SymbolLocation::Local(slot) => {
                self.emit_byte_or_u16_opcode(Opcode::GetLocal, Opcode::GetLocal16, slot, span);
            }
            SymbolLocation::Global => {
                let name_obj = crate::heap::Object::String(name.to_string());
                let obj_idx = self.heap.add_object(name_obj);
                let name_idx = self.chunk.add_constant(Value::Object(obj_idx));
                self.emit_byte_or_u16_opcode(
                    Opcode::GetGlobal,
                    Opcode::GetGlobal16,
                    name_idx,
                    span,
                );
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
            Expression::New(new_expr) => {
                // --- Step 1: Find the object's definition ---
                let definition = self
                    .object_definitions
                    .get(&new_expr.name.name)
                    .ok_or_else(|| CompilerError::UndefinedVariable {
                        name: new_expr.name.name.clone(),
                        span: new_expr.name.span,
                        src: self.named_source.clone(),
                    })?
                    .clone();

                let mut field_type_counts: HashMap<String, usize> = HashMap::default();
                for (_, type_name) in &definition.fields {
                    *field_type_counts.entry(type_name.clone()).or_insert(0) += 1;
                }
                let ambiguous_types: std::collections::HashSet<String> = field_type_counts
                    .into_iter()
                    .filter(|(_, count)| *count > 1)
                    .map(|(name, _)| name)
                    .collect();

                // 2. Now, only check the POSITIONAL arguments.
                if !ambiguous_types.is_empty() {
                    for arg in &new_expr.arguments {
                        if let ast::ObjectInitializer::Positional(value_expr) = arg {
                            // 3. Infer the type of the positional argument's value.
                            if let Some(inferred_type) = self.infer_expression_type(value_expr) {
                                // 4. If its type is one of the ambiguous types, then it's an error.
                                if ambiguous_types.contains(inferred_type) {
                                    return Err(CompilerError::AmbiguousObjectConstruction {
                                        object_name: definition.name.clone(),
                                        span: value_expr.span(), // Point directly at the ambiguous value!
                                        src: self.named_source.clone(),
                                    });
                                }
                            }
                        }
                    }
                }

                // --- Step 3: Generate Bytecode ---
                // First, create the empty instance and leave it on the stack
                let (location, _) = self.resolve_symbol(&new_expr.name.name).unwrap(); // Should not fail
                self.emit_get_op_for_location(location, &new_expr.name.name, new_expr.name.span);
                self.chunk
                    .write_byte(Opcode::NewInstance as u8, new_expr.span);

                // Now, iterate through initializers and emit SetField opcodes
                for (i, arg) in new_expr.arguments.into_iter().enumerate() {
                    let (field_name, value) = match arg {
                        ast::ObjectInitializer::Positional(val) => {
                            // Infer field name by position
                            (definition.fields[i].0.clone(), val)
                        }
                        ast::ObjectInitializer::Named { name, value } => (name.name, value),
                    };

                    // The instance is on the stack. We need to duplicate it for each SetField call.
                    // Since we don't have a DUP opcode, we'll do this sequence:
                    // STACK: [..., instance]
                    // 1. Compile value -> STACK: [..., instance, value]
                    // 2. Add field name to constant pool
                    // 3. Emit SetField
                    // The VM's SetField should be modified to leave the instance on the stack.
                    // OR, the SetField opcode should take the value from the top, but the instance from below.
                    // For now, let's assume a simple sequence and that the VM can handle it.

                    // This sequence relies on the instance remaining on the stack after SetField.
                    // The current VM's SetField pops the instance. Let's adjust for that.
                    // The result of `SetField` is the value, we pop it and then re-load the instance.
                    // This is inefficient but works without a DUP opcode. A better VM would have DUP.

                    // STACK should be [..., instance]
                    // we'll pop it, set a field, then push it back. This is wrong.

                    // The correct sequence, given the current VM:
                    // The `NewInstance` leaves the new instance on the stack. That will be the final result.
                    // For each field, we need to DUPLICATE this value. A simple DUP opcode would be best.
                    // Lacking that, this logic becomes very complex.

                    // Let's assume a DUP opcode for simplicity, and you can implement it in the VM.
                    // Opcode::Dup would just push a copy of stack.last().

                    // self.chunk.write_byte(Opcode::Dup as u8, value.span()); // Assumed opcode
                    self.compile_expression(value)?;

                    let field_name_obj = heap::Object::String(field_name);
                    let field_name_idx = self.heap.add_object(field_name_obj);
                    let const_idx = self.chunk.add_constant(Value::Object(field_name_idx));

                    self.chunk.write_byte(Opcode::SetField as u8, new_expr.span);
                    self.chunk.write_byte(const_idx as u8, new_expr.span);

                    // SetField leaves the assigned value on the stack. We need to pop it
                    // to get back to our instance for the next field assignment.
                    //self.chunk.write_byte(Opcode::Pop as u8, new_expr.span);
                }
            }

            Expression::MemberAccess(ma) => {
                // 1. Compile the object expression (e.g., `p`).
                self.compile_expression(*ma.object)?;
                // 2. Add the member name as a string constant.
                let member_name_obj = heap::Object::String(ma.member.name);
                let member_idx = self.heap.add_object(member_name_obj);
                let const_idx = self.chunk.add_constant(Value::Object(member_idx));

                // 3. Emit GetField opcode...
                self.chunk.write_byte(Opcode::GetField as u8, ma.span);

                // --- THE CORRECT FIX ---
                // ...followed immediately by its operand (the constant index).
                // This replaces the entire `emit_byte_or_u16_opcode` block.
                self.chunk.write_byte(const_idx as u8, ma.span);
            }
            Expression::Vector(a) => {
                let num_elements = a.elements.len();
                let span = a.span;

                for element in a.elements {
                    self.compile_expression(element)?;
                }

                self.emit_byte_or_u16_opcode(
                    Opcode::BuildVector,
                    Opcode::BuildVector,
                    num_elements,
                    span,
                );
            }
            Expression::Path(path_expr) => {
                // A Path expression like `user::new` is almost always immediately
                // followed by `(...)` to become a function call. The parser handles
                // wrapping the `Path` inside a `FunctionCall` expression.
                //
                // If the compiler sees a "raw" Path, it means we have code like:
                // let my_func = user::new;
                //
                // This is for treating functions as first-class values.
                // We haven't implemented that yet, so for now, this is an error.
                // We'll throw a temporary `todo!()` to make the code compile.
                todo!("First-class functions (raw path expressions) are not yet implemented");
            }
            Expression::Identifier(id) => {
                let (location, _) = self.resolve_symbol(&id.name).ok_or_else(|| {
                    CompilerError::UndefinedVariable {
                        name: id.name.clone(),
                        span: id.span,
                        src: self.named_source.clone(),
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
                let idx = self.chunk.add_constant(Value::Bool(b.value));
                self.emit_constant(idx, b.span);
            }

            Expression::StringLiteral(s) => {
                let string_obj = crate::heap::Object::String(s.value);
                let obj_idx = self.heap.add_object(string_obj);
                let idx = self.chunk.add_constant(Value::Object(obj_idx));
                self.emit_constant(idx, s.span);
            }
            Expression::Grouped(g) => {
                self.compile_expression(*g.expression)?;
            }
            Expression::Binary(b) => {
                let op_span = b.span;
                // e// println! (
                //     "Compiling binary expression. Before left. Locals: {locals:?}",
                //     locals = self.locals
                // );
                self.compile_expression(*b.left)?;
                // e// println! (
                //     "Compiling binary expression. Before right. Locals: {locals:?}",
                //     locals = self.locals
                // );
                self.compile_expression(*b.right)?;
                // e// println! (
                //     "Compiling binary expression. After right. Locals: {locals:?}",
                //     locals = self.locals
                // );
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
            Expression::NumLiteral(n) => {
                let idx = self.chunk.add_constant(Value::Num(n.value));
                self.emit_constant(idx, n.span);
            }
            Expression::FunctionCall(function_call_expression) => {
                self.function_call_expression_branch(function_call_expression)?;
            }
        }
        Ok(())
    }

    pub fn emit_constant(&mut self, idx: usize, span: SourceSpan) {
        self.emit_byte_or_u16_opcode(Opcode::Constant, Opcode::Constant16, idx, span);
    }

    fn emit_byte_or_u16_opcode(
        &mut self,
        opcode_byte: Opcode,
        opcode_u16: Opcode,
        value: usize,
        span: SourceSpan,
    ) {
        if value > 255 {
            self.chunk.write_byte(opcode_u16 as u8, span);
            self.chunk.write_u16(value as u16, span);
        } else {
            self.chunk.write_byte(opcode_byte as u8, span);
            self.chunk.write_byte(value as u8, span);
        }
    }

    fn emit_jump(&mut self, opcode: Opcode, span: SourceSpan) -> usize {
        self.chunk.write_byte(opcode as u8, span);
        self.chunk.write_u16(0, span); // Placeholder for the jump offset
        self.chunk.code.len() - 2 // Return the location of the placeholder
    }

    fn patch_jump(&mut self, jump_location: usize) {
        let jump_target = self.chunk.code.len();
        self.chunk.code[jump_location] = (jump_target >> 8) as u8;
        self.chunk.code[jump_location + 1] = (jump_target & 0xFF) as u8;
    }
}
