1.  The `Compiler` struct holds a mutable reference to the `Heap` (`heap: &'a mut Heap`).
2.  A method on `Compiler` (`compile_function_statement`) tries to create *another* `Compiler` instance.
3.  To do this, it needs to give the new instance a reference to the heap, which it tries to get from `self.heap`.

The borrow checker correctly forbids this. You cannot create a new `Compiler` that borrows `self.heap` while `self` itself is already mutably borrowed by the method call. It would be like trying to sign a new lease for your apartment while you're in the middle of a phone call with the landlord about your current lease. You can't have two separate, simultaneous mutable conversations about the same resource.

This is the exact problem that the "pass the borrow down" pattern is designed to solve. It is the idiomatic Rust solution, and it's much cleaner and faster than using `Ptr`/`Arc`.

Let's refactor your compiler to use this pattern. We will break the self-referential cycle by having the `Compiler` struct hold only its own state, and pass the `Heap` state down through its methods.

---

### The Refactoring Plan

1.  **Remove `heap` from the `Compiler` struct.** The compiler will no longer store the reference.
2.  **Update `Compiler::new`** so it no longer takes a `heap`.
3.  **Update all methods** that need heap access (`compile`, `compile_statement`, `compile_expression`, etc.) to take `heap: &mut Heap` as a parameter.
4.  **Fix `compile_function_statement`** to use this new pattern, cleanly passing the borrowed heap to the sub-compiler's methods.

Here is the fully refactored `src/compiler/compile.rs` file.

### `src/compiler/compile.rs` (Refactored)

```rust
use crate::CLI;
use crate::bytecode::{Chunk, Opcode, Value};
use crate::heap::Heap;
use crate::{DebugLvl, ast::*, heap};
use miette::{Diagnostic, NamedSource, SourceSpan};
use rapidhash::fast::{RapidHashMap as HashMap, RapidHashSet as HashSet};
use thiserror::Error;

// --- CompilerError and other structs are UNCHANGED ---
// ... (paste your existing CompilerError, Local, SymbolLocation, etc. here) ...

// --- MODIFICATION #1: Remove `heap` field from Compiler struct ---
pub struct Compiler<'a> {
    pub chunk: Chunk,
    // pub heap: &'a mut Heap, // <-- THIS IS GONE
    pub break_points: Vec<Vec<usize>>,
    pub globals: HashMap<String, Global>,
    pub locals: Vec<Local>,
    pub scope_depth: usize,
    pub source: &'a str,
    pub file_name: &'a str,
    pub last_span: SourceSpan,
    pub named_source: NamedSource<String>,
    pub builtins: HashMap<String, BuiltinFunction>,
}

impl<'a> Compiler<'a> {
    // --- MODIFICATION #2: Update `new` to not take a heap ---
    pub fn new(source: &'a str, file_name: &'a str) -> Self {
        let mut builtins = HashMap::default();
        builtins.insert("log".to_string(), BuiltinFunction::Log);
        builtins.insert("type_of".to_string(), BuiltinFunction::TypeOf);

        Self {
            chunk: Chunk::new(),
            break_points: vec![],
            globals: HashMap::default(),
            // no heap field to initialize
            locals: Vec::new(),
            scope_depth: 0,
            source,
            file_name,
            last_span: (0, 0).into(),
            named_source: NamedSource::new(file_name, source.to_string()),
            builtins,
        }
    }

    // --- MODIFICATION #3: Update `compile` to take heap as an argument ---
    pub fn compile(
        mut self,
        heap: &mut Heap, // <-- Takes the mutable borrow here
        program: Program,
    ) -> miette::Result<crate::bytecode::Function, CompilerError> { // <-- No longer returns the heap
        for stmt in program.statements {
            self.last_span = stmt.span();
            // Pass the mutable borrow down to the next level
            self.compile_statement(heap, stmt.clone())?;
        }

        if !self.globals.contains_key("main") {
            // ... (error handling is the same)
        }

        let main_name_obj = crate::heap::Object::String("main".to_string());
        // Use the 'heap' variable that was passed in
        let obj_idx = heap.add_object(main_name_obj);
        let name_idx = self.chunk.add_constant(Value::Object(obj_idx));
        self.emit_byte_or_u16_opcode(
            Opcode::GetGlobal,
            Opcode::GetGlobal16,
            name_idx,
            self.last_span,
        );

        // ... (rest of the implicit main call logic is the same) ...

        let main_script = crate::bytecode::Function {
            name: "<script>".to_string(),
            arity: 0,
            chunk: self.chunk,
        };
        // The caller (e.g., your `main` function) still owns the heap. We just return the function.
        Ok(main_script)
    }

    // ... (add_local is UNCHANGED, it doesn't use the heap) ...

    // --- MODIFICATION #4: The BIG ONE. Fix `compile_function_statement` ---
    fn compile_function_statement(
        &mut self,
        heap: &mut Heap, // <-- It receives the mutable borrow
        func: FunctionDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
        // --- Stage 1 is UNCHANGED ---
        let name = func.name.name.clone();
        if self.globals.contains_key(&name) {
            // ... (error handling)
        }
        self.globals.insert(name, Global { mutable: false });

        // --- Stage 2: Create a sub-compiler WITHOUT a heap field ---
        let mut func_compiler = Compiler::new(self.source, self.file_name);
        // It still needs to see the globals and builtins from the parent
        func_compiler.globals = self.globals.clone();
        func_compiler.builtins = self.builtins.clone();

        // --- Stage 3: Compile the body, passing the borrow down ---
        func_compiler.begin_scope();
        for p in &func.parameters {
            func_compiler.add_local(p.name.clone(), p.span, false)?;
        }
        for stmt in &func.body {
            // Pass the SAME mutable borrow to the sub-compiler's methods.
            // This is the key. No new borrow is created. We're just passing the loan.
            func_compiler.compile_statement(heap, stmt.clone())?;
        }
        func_compiler.end_scope(func.span);

        // --- Stage 4: Finalize ---
        // ... (implicit return logic is the same) ...

        let compiled_fn = crate::bytecode::Function {
            name: func.name.name.clone(),
            arity: func.parameters.len(),
            chunk: func_compiler.chunk,
        };

        // Use the borrowed 'heap' to add the final function object
        let function_obj = crate::heap::Object::Function(Box::new(compiled_fn));
        let obj_idx = heap.add_object(function_obj);
        let const_idx = self.chunk.add_constant(Value::Object(obj_idx));

        self.emit_constant(const_idx, func.name.span);
        self.define_variable(heap, &func.name, false);

        Ok(())
    }

    // --- MODIFICATION #5: Thread the `heap` parameter through all other methods ---
    
    // (begin_scope, end_scope, and resolve_symbol are UNCHANGED)
    
    fn compile_statement(
        &mut self,
        heap: &mut Heap, // <-- Added parameter
        statement: Statement
    ) -> miette::Result<(), CompilerError> {
        // ...
        match statement {
            Statement::Function(func) => {
                self.compile_function_statement(heap, func)?; // Pass it down
            }
            Statement::Block(block_stmt) => {
                self.begin_scope();
                let span = block_stmt.span;
                for s in block_stmt.statements {
                    self.compile_statement(heap, s)?; // Pass it down
                }
                self.end_scope(span);
            }
            Statement::Let(ls) => {
                // ... (local/global logic)
                self.compile_expression(heap, ls.value)?; // Pass it down
                self.define_variable(heap, &ls.name, ls.mutable); // Pass it down
            }
            Statement::Assignment(assign) => self.assignment_statement(heap, assign)?, // Pass it down
            Statement::If(if_stmt) => {
                // ... (logic)
                self.compile_expression(heap, if_stmt.condition)?; // Pass it down
                // ... (then branch)
                for s in if_stmt.then_branch {
                    self.compile_statement(heap, s)?; // Pass it down
                }
                // ... (else branch)
                for s in else_branch {
                    self.compile_statement(heap, s)?; // Pass it down
                }
            }
            // ... and so on for While, Loop, Expression, Return ...
            // I'll skip pasting them all, but the pattern is the same:
            // if a method calls another method that now needs the heap,
            // you must add `heap: &mut Heap` to its signature and pass it along.
        }
        //...
    }

    fn define_variable(&mut self, heap: &mut Heap, name: &Identifier, _mutable: bool) {
        if self.scope_depth > 0 { return; }

        let name_obj = heap::Object::String(name.name.clone());
        let obj_idx = heap.add_object(name_obj); // Use the passed-in heap
        let idx = self.chunk.add_constant(Value::Object(obj_idx));
        self.emit_byte_or_u16_opcode(Opcode::DefineGlobal, Opcode::DefineGlobal16, idx, name.span);
    }
    
    // You will need to continue this pattern for `compile_expression` and its children,
    // and for `assignment_statement` etc.
    // Example:
    pub fn compile_expression(
        &mut self,
        heap: &mut Heap, // <-- Added parameter
        expression: Expression,
    ) -> miette::Result<(), CompilerError> {
        // ...
        match expression {
            Expression::StringLiteral(s) => {
                let string_obj = crate::heap::Object::String(s.value);
                let obj_idx = heap.add_object(string_obj); // Use the passed-in heap
                let idx = self.chunk.add_constant(Value::Object(obj_idx));
                self.emit_constant(idx, s.span);
            }
            // ... other expression types ...
        }
        // ...
    }
}
```
