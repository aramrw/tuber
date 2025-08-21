use std::sync::Arc;

use miette::SourceSpan;

use crate::{
    Opcode, Value,
    ast::{
        AssignmentOperator, AssignmentStatement, LetStatement, MemberAssignmentStatement,
        ObjectDeclarationStatement, Type,
    },
    compiler::compile::{Compiler, CompilerError, Global, Local, ObjectDefinition, SymbolLocation},
    heap,
};

impl<'a> Compiler<'a> {
    pub fn compile_object_declaration_statement(
        &mut self,
        decl: ObjectDeclarationStatement,
    ) -> miette::Result<(), CompilerError> {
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
        Ok(())
    }

    pub fn compile_let_statement(&mut self, ls: LetStatement) -> miette::Result<(), CompilerError> {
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
                l.depth.is_some() && l.depth.unwrap() == self.scope_depth && l.name == ls.name.name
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
        Ok(())
    }
}
