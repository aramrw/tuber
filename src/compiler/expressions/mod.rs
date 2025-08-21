use rapidhash::fast::RapidHashMap as HashMap;

use crate::{
    Compiler, Opcode, Value,
    ast::{self, BinaryOperator, Expression, Type, UnaryOperator},
    compiler::compile::CompilerError,
    heap,
};

mod init;

impl<'a> Compiler<'a> {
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
                // 1. Check if the base of the path (e.g., `icecream`) is a known enum definition.
                if let Some(enum_def) = self.enum_definitions.get(&path_expr.base.name).cloned() {
                    // 2. If it is, find the specific variant's tag (e.g., `vanilla` -> `0`).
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

                // If the path was not a valid enum variant, it might be a first-class function
                // or another feature in the future. For now, we'll keep a more specific panic.
                todo!("Path expressions for non-enum types are not yet implemented");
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
}
