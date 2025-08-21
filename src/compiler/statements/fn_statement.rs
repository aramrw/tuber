use crate::ast::FunctionDeclarationStatement;
use crate::{
    Chunk, Compiler, Opcode, Value,
    compiler::compile::{CompilerError, Global},
};

impl<'a> Compiler<'a> {
    pub fn compile_function_statement(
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
}
