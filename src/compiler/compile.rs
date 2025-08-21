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
    pub name: String,
    pub _type: Option<Type>,
    /// The scope depth at which the variable was declared.
    pub depth: Option<usize>,
    /// Is the variable mutable?
    pub mutable: bool,
}

/// Describes where a symbol was found.
#[derive(Clone, Copy, Debug)]
pub enum SymbolLocation {
    Global,
    Local(usize),
}

#[derive(Debug, Clone, Copy)]
pub enum BuiltinFunction {
    Log,
    TypeOf,
    EnumConstructor,
}

#[derive(Clone, Debug, Copy)]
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
            enum_definitions: HashMap::default(),
        }
    }

    pub fn resolve_expression_type(&self, expression: &Expression) -> Option<Type> {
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

    pub fn resolve_variant(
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
    pub fn infer_expression_type(&self, expr: &Expression) -> Option<&'static str> {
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

    pub fn add_local(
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

    pub fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    pub fn end_scope(&mut self, span: SourceSpan) {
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


    pub fn compile_enum_declaration(
        &mut self,
        decl: EnumDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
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


    pub fn define_variable(&mut self, name: &Identifier, _mutable: bool) {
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

    pub fn emit_constant(&mut self, idx: usize, span: SourceSpan) {
        self.emit_byte_or_u16_opcode(Opcode::Constant, Opcode::Constant16, idx, span);
    }

    pub fn emit_byte_or_u16_opcode(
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

    pub fn emit_jump(&mut self, opcode: Opcode, span: SourceSpan) -> usize {
        self.chunk.write_byte(opcode as u8, span);
        self.chunk.write_u16(0, span); // Placeholder for the jump offset
        self.chunk.code.len() - 2 // Return the location of the placeholder
    }

    pub fn patch_jump(&mut self, jump_location: usize) {
        let jump_target = self.chunk.code.len();
        self.chunk.code[jump_location] = (jump_target >> 8) as u8;
        self.chunk.code[jump_location + 1] = (jump_target & 0xFF) as u8;
    }
}
