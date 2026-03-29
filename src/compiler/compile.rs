use std::sync::Arc;

use crate::bytecode::{Chunk, Opcode, Value};
use crate::heap::Heap;
use crate::{CLI, PlRwLock, ast, bytecode};
use crate::{DebugLvl, ast::*, heap};
use miette::{Diagnostic, NamedSource, SourceSpan};
use rapidhash::fast::{HashMapExt, RapidHashMap as HashMap};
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

    #[error("Ambiguous enum variant '{name}'.")]
    #[diagnostic(help(
        "The compiler found multiple enums with a variant named '{name}'. Qualify it with the enum name, e.g., 'MyEnum::{name}'."
    ))]
    AmbiguousEnumVariant {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Ambiguous variant")]
        span: SourceSpan,
    },

    #[error("Unknown enum variant '{name}'.")]
    #[diagnostic(help("No enum in scope has a variant named '{name}'."))]
    UnknownEnumVariant {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Unknown variant")]
        span: SourceSpan,
    },

    #[error("Cannot call empty function '{name}'")]
    #[diagnostic(help(
        "Empty functions can only be declared, add to it's body to be able to call it"
    ))]
    CallToEmptyFunction {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("'{name}' called here")]
        span: SourceSpan,
        #[label("'{name}' is declared here, but has no body")]
        declaration_span: SourceSpan,
    },

    #[error("'{object_name}' has no field named '{field_name}'.")]
    //#[diagnostic(help("Ensure you are using the correct field names defined in the object."))]
    UnknownField {
        object_name: String,
        field_name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Unknown field '{field_name}'")]
        span: SourceSpan,
    },

    #[error("No main function found")]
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
        "Objects with duplicate field types must be named for at least the ambiguous fields."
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
    _type: Option<Type>,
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
pub enum Global {
    Variable { mutable: bool },
    // Store the span of the function declaration for rich error messages.
    EmptyFunction { declaration_span: SourceSpan },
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
    pub enum_definitions: HashMap<String, Arc<heap::EnumDefinition>>,
}

impl<'a> Compiler<'a> {
    pub fn new(source: &'a str, file_name: &'a str, heap: &'a mut Heap) -> Self {
        let mut builtins = HashMap::default();
        builtins.insert("log".to_string(), BuiltinFunction::Log);
        builtins.insert("typeof".to_string(), BuiltinFunction::TypeOf);

        // e// println! ("Compiler::new called. Initializing builtins: {builtins:?}");
        let mut initial_globals = HashMap::default();
        initial_globals.insert("math::abs".to_string(), Global::Variable { mutable: false });
        initial_globals.insert("math::max".to_string(), Global::Variable { mutable: false });
        initial_globals.insert("rand::random".to_string(), Global::Variable { mutable: false });
        initial_globals.insert("core::clear_screen".to_string(), Global::Variable { mutable: false });
        initial_globals.insert("core::sleep".to_string(), Global::Variable { mutable: false });

        Self {
            chunk: Chunk::new(),
            break_points: vec![],
            globals: Arc::new(PlRwLock::new(initial_globals)),
            heap,
            locals: Vec::new(),
            scope_depth: 0,
            source,
            object_definitions: HashMap::default(),
            file_name,
            last_span: (0, 0).into(),
            named_source: NamedSource::new(file_name, source.to_string()),
            builtins,
            enum_definitions: HashMap::default(),
        }
    }

    fn resolve_expression_type(&self, expression: &Expression) -> Option<Type> {
        match expression {
            Expression::Identifier(id) => {
                // Search locals from innermost to outermost scope.
                if let Some(local) = self.locals.iter().rev().find(|l| l.name == id.name) {
                    return local._type.clone();
                }
                // Future: check globals.
                None
            }
            Expression::New(new_expr) => {
                // The type of a `new` expression is the class name itself.
                Some(Type::Identifier(new_expr.name.clone()))
            }
            Expression::Path(path_expr) => {
                // The type of an enum path `Enum::Variant` is the `Enum`.
                if self.enum_definitions.contains_key(&path_expr.base.name) {
                    Some(Type::Identifier(path_expr.base.clone()))
                } else {
                    None
                }
            }
            Expression::Vector(_) => {
                // <--- ADD THIS MATCH ARM
                Some(Type::Identifier(Identifier {
                    name: "Vector".to_string(),
                    // A proper implementation would track spans better.
                    // For now, an empty span is okay for type resolution.
                    span: (0, 0).into(),
                }))
            }
            _ => None,
        }
    }

    fn resolve_variant(
        &self,
        variant_name: &str,
        span: SourceSpan,
    ) -> miette::Result<(Arc<heap::EnumDefinition>, u8), CompilerError> {
        let mut found_enums = Vec::new();
        for enum_def in self.enum_definitions.values() {
            if let Some(tag) = enum_def.variants.get(variant_name) {
                found_enums.push((enum_def.clone(), *tag));
            }
        }

        if found_enums.is_empty() {
            Err(CompilerError::UnknownEnumVariant {
                name: variant_name.to_string(),
                span,
                src: self.named_source.clone(),
            })
        } else if found_enums.len() > 1 {
            Err(CompilerError::AmbiguousEnumVariant {
                name: variant_name.to_string(),
                span,
                src: self.named_source.clone(),
            })
        } else {
            Ok(found_enums.remove(0))
        }
    }

    /// A simple helper to infer the type name of a literal expression.
    /// This is a simplified form of type checking for constructor validation.
    fn infer_expression_type(&self, expr: &Expression) -> Option<&'static str> {
        match expr {
            Expression::FloatLiteral(_) => Some("f64"),
            Expression::StringLiteral(_) => Some("string"),
            Expression::BoolLiteral(_) => Some("bool"),
            // we can't know the type of variables or function calls at this stage,
            // so we return none. a full type-checker would handle this.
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
        _type: Option<Type>,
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
            _type,                         // Use the new parameter here
            depth: Some(self.scope_depth), // locals are initialized immediately
            mutable,
        });
        Ok(())
    }

    fn compile_function_statement(
        &mut self,
        func: FunctionDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
        let name = func.name.name.clone();

        //  check if the function is empty and not 'main'.
        if func.body.is_empty() && name != "main" {
            // if so, register it as a declaration-only placeholder.
            // we do not compile it, but the compiler is now aware of it.
            self.globals.write().insert(
                name,
                Global::EmptyFunction {
                    declaration_span: func.span,
                },
            );
            return Ok(());
        }

        // --- Stage 1: Register the function in the parent compiler's scope ---
        let name = func.name.name.clone();
        if self.globals.read().contains_key(&name) {
            return Err(CompilerError::VariableAlreadyDeclared {
                name: name,
                span: func.name.span,
                src: self.named_source.clone(),
            });
        }
        self.globals
            .write()
            .insert(name, Global::Variable { mutable: false });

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
            enum_definitions: self.enum_definitions.clone(),
        };

        // --- Stage 3: Compile the function body using the new context ---
        func_compiler.begin_scope();

        // Add parameters as the first locals in the function's scope
        for p in &func.parameters {
            // Pass the parameter's type annotation as the fourth argument
            func_compiler.add_local(
                p.name.name.clone(),
                p.span,
                false,
                Some(p.type_annotation.clone()),
            )?;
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
            match global {
                Global::Variable { mutable } => {
                    return Some((SymbolLocation::Global, *mutable));
                }
                // An empty function is a valid symbol, but it's not a variable.
                // For the purposes of assignment checks, we treat it as immutable.
                // The function call logic will handle the specific error.
                Global::EmptyFunction { .. } => {
                    return Some((SymbolLocation::Global, false));
                }
            }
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
            Statement::Impl(impl_stmt) => {
                // <--- ADD THIS ENTIRE MATCH ARM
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
            Statement::Let(ls) => {
                // 1. Determine the variable's type.
                let type_info = if let Some(type_ann) = ls.type_annotation {
                    // Priority 1: Use the explicit type annotation if it exists.
                    Some(type_ann)
                } else {
                    // Priority 2: Infer the type from the value being assigned.
                    self.resolve_expression_type(&ls.value)
                };

                // 2. Compile the expression to place its value on the stack.
                self.compile_expression(ls.value)?;

                // 3. Add the variable to the current scope's metadata, including its type.
                if self.scope_depth > 0 {
                    // First check for redeclaration in the same scope.
                    if self.locals.iter().rev().any(|l| {
                        l.depth.is_some()
                            && l.depth.unwrap() == self.scope_depth
                            && l.name == ls.name.name
                    }) {
                        return Err(CompilerError::VariableAlreadyDeclared {
                            name: ls.name.name,
                            span: ls.name.span,
                            src: self.named_source.clone(),
                        });
                    }
                    // Add the new local with its type information.
                    self.locals.push(Local {
                        name: ls.name.name.clone(),
                        _type: type_info,
                        depth: Some(self.scope_depth),
                        mutable: ls.mutable,
                    });
                } else {
                    // Global variable logic remains the same, but you could add type info here too.
                    if !self.globals.read().contains_key(&ls.name.name) {
                        self.globals.write().insert(
                            ls.name.name.clone(),
                            Global::Variable {
                                mutable: ls.mutable,
                            },
                        );
                    } else {
                        return Err(CompilerError::VariableAlreadyDeclared {
                            name: ls.name.name,
                            span: ls.name.span,
                            src: self.named_source.clone(),
                        });
                    }
                }

                // 4. For globals, emit the instruction to define it. (This is a no-op for locals).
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
                    // classes are immutable
                    Global::Variable { mutable: false },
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
                self.chunk.write_byte(const_idx as u8, assign.span);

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

    fn compile_enum_declaration(
        &mut self,
        decl: EnumDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
        let reserved_namespaces = ["math", "fs", "core", "rand"];
        if reserved_namespaces.contains(&decl.name.name.as_str()) {
            return Err(CompilerError::VariableAlreadyDeclared {
                name: format!("'{}' is a reserved module name", decl.name.name),
                span: decl.name.span,
                src: self.named_source.clone(),
            });
        }

        let mut variants = HashMap::with_capacity(decl.variants.len());
        for (i, variant) in decl.variants.iter().enumerate() {
            // --- FIX: Clone the name to give ownership to the HashMap ---
            variants.insert(variant.name.name.clone(), i as u8);
        }

        let definition = heap::EnumDefinition {
            name: decl.name.name.clone(),
            variants,
        };
        self.enum_definitions
            .insert(decl.name.name.clone(), Arc::new(definition.clone()));

        let enum_def_obj = heap::Object::EnumDef(definition);
        let obj_idx = self.heap.add_object(enum_def_obj);
        let const_idx = self.chunk.add_constant(Value::Object(obj_idx));
        self.emit_constant(const_idx, decl.span);
        self.define_variable(&decl.name, false);
        Ok(())
    }

    fn compile_match_statement(
        &mut self,
        stmt: MatchStatement,
    ) -> miette::Result<(), CompilerError> {
        self.compile_expression(stmt.expression)?;
        let mut end_jumps = vec![];

        // --- START: MODIFICATION ---
        // Keep track of whether we've seen a wildcard to handle non-exhaustive matches.
        let mut has_wildcard = false;
        // --- END: MODIFICATION ---

        for arm in stmt.arms {
            match arm.pattern.kind {
                MatchPatternKind::Variant {
                    ref enum_name,
                    ref variant_name,
                    ref binding,
                } => {
                    let (_enum_def, expected_tag) = if let Some(en) = enum_name {
                        let definition = self.enum_definitions.get(&en.name).ok_or_else(|| {
                            CompilerError::UndefinedVariable {
                                name: en.name.clone(),
                                span: en.span,
                                src: self.named_source.clone(),
                            }
                        })?;
                        let tag = definition.variants.get(&variant_name.name).ok_or_else(|| {
                            CompilerError::UnknownEnumVariant {
                                name: variant_name.name.clone(),
                                span: variant_name.span,
                                src: self.named_source.clone(),
                            }
                        })?;
                        (definition.clone(), *tag)
                    } else {
                        self.resolve_variant(&variant_name.name, variant_name.span)?
                    };

                    // This logic remains the same
                    self.chunk.write_byte(Opcode::Dup as u8, arm.pattern.span);
                    self.chunk
                        .write_byte(Opcode::GetEnumTag as u8, arm.pattern.span);
                    let tag_idx = self.chunk.add_constant(Value::Float(expected_tag as f64));
                    self.emit_constant(tag_idx, arm.pattern.span);
                    self.chunk.write_byte(Opcode::Equal as u8, arm.pattern.span);

                    let jump_if_not_match = self.emit_jump(Opcode::JumpIfFalse, arm.pattern.span);
                    self.chunk.write_byte(Opcode::Pop as u8, arm.pattern.span);

                    self.begin_scope();
                    if let Some(bind) = binding {
                        self.chunk
                            .write_byte(Opcode::GetEnumPayload as u8, bind.span);
                        self.add_local(bind.name.clone(), bind.span, false, None)?;
                    } else {
                        self.chunk.write_byte(Opcode::Pop as u8, arm.pattern.span);
                    }

                    for statement in arm.body {
                        self.compile_statement(statement)?;
                    }
                    self.end_scope(arm.span);
                    end_jumps.push(self.emit_jump(Opcode::Jump, arm.span));
                    self.patch_jump(jump_if_not_match);
                    // We pop here because if the tag didn't match, the duplicated value
                    // is still on the stack.
                    self.chunk.write_byte(Opcode::Pop as u8, arm.pattern.span);
                }
                MatchPatternKind::Wildcard => {
                    // --- START: NEW WILDCARD LOGIC ---
                    has_wildcard = true;

                    // The wildcard matches anything, so we just pop the value
                    // being matched and execute the body.
                    self.chunk.write_byte(Opcode::Pop as u8, arm.span);

                    self.begin_scope();
                    for statement in arm.body {
                        self.compile_statement(statement)?;
                    }
                    self.end_scope(arm.span);
                    // A wildcard arm doesn't need to jump to the end because it's always last.
                    // But if we add error checking for it not being last, we'd add a jump here.
                    // --- END: NEW WILDCARD LOGIC ---
                }
            }
        }

        // --- START: MODIFICATION ---
        // If no wildcard was found, the match might not be exhaustive.
        // Pop the original value off the stack if no arms were matched.
        if !has_wildcard {
            self.chunk.write_byte(Opcode::Pop as u8, stmt.span);
        }
        // --- END: MODIFICATION ---

        for jump in end_jumps {
            self.patch_jump(jump);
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
            Expression::EnumShorthand(variant_ident) => {
                let (_enum_def, tag) =
                    self.resolve_variant(&variant_ident.name, variant_ident.span)?;

                let null_idx = self.chunk.add_constant(Value::Null);
                self.emit_constant(null_idx, variant_ident.span);
                self.chunk
                    .write_byte(Opcode::BuildEnum as u8, variant_ident.span);
                self.chunk.write_byte(tag, variant_ident.span);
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

                // --- Step 2: Perform Ambiguity Checks (on positional args) ---
                let mut field_type_counts: HashMap<String, usize> = HashMap::default();
                for (_, type_name) in &definition.fields {
                    *field_type_counts.entry(type_name.clone()).or_insert(0) += 1;
                }
                let ambiguous_types: std::collections::HashSet<String> = field_type_counts
                    .into_iter()
                    .filter(|(_, count)| *count > 1)
                    .map(|(name, _)| name)
                    .collect();

                if !ambiguous_types.is_empty() {
                    for arg in &new_expr.arguments {
                        if let ast::ObjectInitializer::Positional(value_expr) = arg {
                            if let Some(inferred_type) = self.infer_expression_type(value_expr) {
                                if ambiguous_types.contains(inferred_type) {
                                    return Err(CompilerError::AmbiguousObjectConstruction {
                                        object_name: definition.name.clone(),
                                        span: value_expr.span(),
                                        src: self.named_source.clone(),
                                    });
                                }
                            }
                        }
                    }
                }

                // --- Step 3: Generate Bytecode for Instance Creation ---
                let (location, _) = self.resolve_symbol(&new_expr.name.name).unwrap();
                self.emit_get_op_for_location(location, &new_expr.name.name, new_expr.name.span);
                self.chunk
                    .write_byte(Opcode::NewInstance as u8, new_expr.span);

                // --- Step 4: Validate and Compile Initializers in a SINGLE LOOP ---
                let valid_field_names: std::collections::HashSet<&str> = definition
                    .fields
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect();

                for (i, arg) in new_expr.arguments.into_iter().enumerate() {
                    let (field_name, value) = match arg {
                        ast::ObjectInitializer::Positional(val) => {
                            // Infer field name by position. This is safe because we know the
                            // number of arguments matches the number of fields if only positional are used.
                            // A more robust compiler would check argument count here.
                            (definition.fields[i].0.clone(), val)
                        }
                        ast::ObjectInitializer::Named { name, value } => {
                            // VALIDATE the field name right here.
                            if !valid_field_names.contains(name.name.as_str()) {
                                return Err(CompilerError::UnknownField {
                                    object_name: definition.name.clone(),
                                    field_name: name.name.clone(),
                                    span: name.span, // Point directly at the incorrect field name
                                    src: self.named_source.clone(),
                                });
                            }
                            (name.name, value)
                        }
                    };

                    // COMPILE the value expression for this field.
                    self.compile_expression(value)?;

                    // GENERATE the SetField opcode for this field.
                    let field_name_obj = heap::Object::String(field_name);
                    let field_name_idx = self.heap.add_object(field_name_obj);
                    let const_idx = self.chunk.add_constant(Value::Object(field_name_idx));

                    self.chunk.write_byte(Opcode::SetField as u8, new_expr.span);
                    self.chunk.write_byte(const_idx as u8, new_expr.span);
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
                // 1. Check if the base of the path
                // (e.g., `icecream`) is a known enum definition.
                if let Some(enum_def) = self.enum_definitions.get(&path_expr.base.name).cloned() {
                    // 2. If it is, find the specific variant's tag
                    // (e.g., `vanilla` -> `0`).
                    if let Some(tag) = enum_def.variants.get(&path_expr.member.name) {
                        // 3. Variants without payloads use `null` as their payload.
                        // We push this value onto the stack first.
                        let null_idx = self.chunk.add_constant(Value::Null);
                        self.emit_constant(null_idx, path_expr.span);

                        // 4. Emit the opcode to build the enum instance.
                        self.chunk
                            .write_byte(Opcode::BuildEnum as u8, path_expr.span);
                        // 5. Write the tag as the operand for the opcode.
                        self.chunk.write_byte(*tag, path_expr.span);

                        // We're done compiling this expression.
                        return Ok(());
                    }
                }

                // If it's not an enum,
                // treat it as a namespaced module function (e.g., `math::abs`)
                let mangled_name = format!("{}::{}", path_expr.base.name, path_expr.member.name);

                // Look up the namespaced global
                let (location, _) = self.resolve_symbol(&mangled_name).ok_or_else(|| {
                    CompilerError::UndefinedVariable {
                        name: mangled_name.clone(),
                        span: path_expr.span,
                        src: self.named_source.clone(),
                    }
                })?;
                // Emit the opcode to get that function and push it to the stack
                self.emit_get_op_for_location(location, &mangled_name, path_expr.span);
                return Ok(());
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
                    BinaryOperator::Subtract => {
                        self.chunk.write_byte(Opcode::Subtract as u8, op_span)
                    }
                    BinaryOperator::Lt => self.chunk.write_byte(Opcode::Less as u8, op_span),
                    BinaryOperator::Gt => self.chunk.write_byte(Opcode::Greater as u8, op_span),
                    BinaryOperator::Geq => self.chunk.write_byte(Opcode::Geq as u8, op_span),
                    BinaryOperator::Leq => self.chunk.write_byte(Opcode::Leq as u8, op_span),
                }
            }
            Expression::FloatLiteral(n) => {
                let idx = self.chunk.add_constant(Value::Float(n.value));
                self.emit_constant(idx, n.span);
            }
            Expression::FunctionCall(fce) => {
                // Check if this is a method call, e.g., `my_obj.my_method()`
                if let Expression::MemberAccess(ma) = *fce.callee {
                    // This is a method call.

                    // 2. Resolve the object's type to find the mangled method name.
                    //    We need to enhance our type resolution for this.
                    //    I had to put this before `compile_expression`
                    //    becuase it got paritally moved by the derefence of the box
                    let object_type = self.resolve_expression_type(&ma.object);

                    // 1. Compile the object (`my_obj`). Its value will be `self`.
                    self.compile_expression(*ma.object)?;

                    if let Some(Type::Identifier(type_ident)) = object_type {
                        let type_name = type_ident.name;
                        let method_name = ma.member.name;
                        let mangled_name = format!("{}::{}", type_name, method_name);

                        let fce_arguments_len = fce.arguments.len();
                        // 3. Compile the arguments.
                        for arg in fce.arguments {
                            self.compile_expression(arg)?;
                        }

                        // 4. Find the compiled function in the globals.
                        let (location, _) =
                            self.resolve_symbol(&mangled_name).ok_or_else(|| {
                                // A better error could be "method not found"
                                CompilerError::UndefinedVariable {
                                    name: mangled_name.clone(),
                                    span: ma.span,
                                    src: self.named_source.clone(),
                                }
                            })?;
                        self.emit_get_op_for_location(location, &mangled_name, ma.span);

                        // 5. Emit the call instruction. Arg count includes `self`.
                        self.chunk.write_byte(Opcode::Call as u8, fce.span);
                        self.chunk
                            .write_byte((fce_arguments_len + 1) as u8, fce.span);
                    } else {
                        // We couldn't figure out the type of the object.
                        // This is where a full type system becomes critical.
                        // For now, let's error out.
                        return Err(CompilerError::UndefinedVariable {
                            name: "Could not resolve type for method call".to_string(),
                            span: ma.span,
                            src: self.named_source.clone(),
                        });
                    }
                } else {
                    // This is a regular function call, e.g., `log()`.
                    // We delegate to the existing logic.
                    self.function_call_expression_branch(fce)?;
                }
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
