use crate::{
    Compiler, Opcode, Value,
    ast::{MatchPatternKind, MatchStatement},
    compiler::compile::CompilerError,
};

impl<'a> Compiler<'a> {
    pub fn compile_match_statement(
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
}
