use clap::{Parser as ClapParser, ValueEnum};
use logos::{Logos, SpannedIter};
use miette::{Diagnostic, NamedSource, SourceSpan};
use parking_lot::RwLock;
use std::iter::Peekable;
use std::path::PathBuf;
use std::sync::LazyLock;
use thiserror::Error;

mod ast;
mod borrow_checker;
mod bytecode;
mod compiler;
pub mod heap;
mod parser;
mod ptr;
mod vm;

pub use crate::bytecode::{Chunk, Opcode, Value};
pub use crate::compiler::compile::Compiler;
use crate::parser::LanguageToken;
pub use crate::vm::VM;

pub use crate::ast::Program;
pub use crate::parser::{Parser, ParserError};

pub type PlRwLock<T> = parking_lot::RwLock<T>;

#[derive(ClapParser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct PaperCompilerArgs {
    #[arg(short, long, default_value = "main.pax")]
    pub file: PathBuf,
    #[arg(value_enum)]
    pub debug_lvl: Option<DebugLvl>,
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum DebugLvl {
    Verbose,
}

pub static CLI: LazyLock<PaperCompilerArgs> = LazyLock::new(|| {
    let args = PaperCompilerArgs::parse();
    args
});

// Placed SourceContext and the static here to be accessible across the crate
pub struct SourceContext {
    pub file_name: String,
    pub source: String,
}

pub static SOURCE_CONTEXT: LazyLock<RwLock<Option<SourceContext>>> =
    LazyLock::new(|| RwLock::new(None));

#[derive(Error, Debug, Diagnostic)]
#[error("Lexing error")]
#[diagnostic(code(paper::lexer::error))]
pub enum LexerError {
    #[error("Invalid Token")]
    #[diagnostic(help("The character(s) do not make up a token."))]
    InvalidToken {
        #[source_code]
        src: NamedSource<String>,
        #[label("Invalid token here")]
        span: SourceSpan,
    },
}

#[derive(Error, Debug, Diagnostic)]
#[error("Indentation error")]
#[diagnostic(code(paper::lexer::indentation_error))]
pub enum IndentationError {
    #[error("Inconsistent indentation")]
    #[diagnostic(help("Ensure that each level of indentation is consistent."))]
    InconsistentIndentation {
        #[source_code]
        src: NamedSource<String>,
        #[label("This line has an inconsistent indentation level")]
        span: SourceSpan,
    },
}

/// Processes the raw token stream to handle newlines and indentation.
/// This function is responsible for inserting `Indent` and `Dedent` tokens.
fn process_indentation(
    mut lexer: Peekable<SpannedIter<LanguageToken>>,
    source: &str,
    file_name: &str,
) -> miette::Result<Vec<(LanguageToken, SourceSpan)>, IndentationError> {
    let mut processed_tokens = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut line_has_tokens = false;
    const TAB_WIDTH: usize = 4; // Define a standard width for tabs

    while let Some((token_result, span)) = lexer.next() {
        let token = match token_result {
            Ok(t) => t,
            Err(_) => {
                let src = NamedSource::new(file_name, source.to_string());
                // Using InconsistentIndentation as a generic error for simplicity.
                // You might want a more specific error for invalid tokens from Logos.
                return Err(IndentationError::InconsistentIndentation {
                    src: src,
                    span: span.into(),
                });
            }
        };

        if token == LanguageToken::Newline {
            if line_has_tokens {
                // --- THE FIX ---
                // Before calculating the next indentation level, skip any
                // subsequent blank lines. This prevents whitespace-only lines
                // from generating spurious Indent/Dedent tokens.
                while let Some((Ok(LanguageToken::Newline), _)) = lexer.peek() {
                    lexer.next(); // Consume the blank line's newline token
                }
                // --- END FIX ---

                let mut next_indent = 0;
                // Now, `lexer.peek()` will see the first token of the next *non-empty*
                // line, or None if we're at the end of the file.
                if let Some((_, next_span)) = lexer.peek() {
                    let offset = next_span.start;
                    let line_start_offset = source[..offset].rfind('\n').map_or(0, |i| i + 1);

                    // --- START: MODIFIED INDENTATION LOGIC ---
                    let indent_str = &source[line_start_offset..offset];
                    let mut visual_indent = 0;
                    for ch in indent_str.chars() {
                        match ch {
                            ' ' => visual_indent += 1,
                            '\t' => visual_indent += TAB_WIDTH,
                            _ => {} // Should not happen if lexer skips non-whitespace
                        }
                    }
                    next_indent = visual_indent;
                    // --- END: MODIFIED INDENTATION LOGIC ---
                }

                let last_indent = *indent_stack.last().unwrap();
                let new_span = (span.start, 1).into();

                if next_indent > last_indent {
                    indent_stack.push(next_indent);
                    processed_tokens.push((LanguageToken::Indent, new_span));
                } else {
                    while next_indent < *indent_stack.last().unwrap() {
                        indent_stack.pop();
                        processed_tokens.push((LanguageToken::Dedent, new_span));
                    }
                    if next_indent != *indent_stack.last().unwrap() {
                        let error_span = (span.start, next_indent).into();
                        return Err(IndentationError::InconsistentIndentation {
                            src: NamedSource::new(file_name, source.to_string()),
                            span: error_span,
                        });
                    }
                }
            }
            line_has_tokens = false;
        } else {
            line_has_tokens = true;
            processed_tokens.push((token.clone(), span.into()));
        }
    }

    let final_span = if let Some((_, s)) = processed_tokens.last() {
        *s
    } else {
        (0, 0).into()
    };
    while indent_stack.len() > 1 {
        indent_stack.pop();
        processed_tokens.push((LanguageToken::Dedent, final_span));
    }

    Ok(processed_tokens)
}

pub fn lex(input: &str, file_name: &str) -> miette::Result<Vec<(LanguageToken, SourceSpan)>> {
    let lexer = LanguageToken::lexer(input).spanned().peekable();

    // The process_indentation function now returns a Result, so we use `?`
    let tokens = process_indentation(lexer, input, file_name)?;

    // Filter out Newline tokens as the parser doesn't need them anymore
    let final_tokens = tokens
        .into_iter()
        .filter(|(tok, _)| *tok != LanguageToken::Newline)
        .collect();

    Ok(final_tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
}
