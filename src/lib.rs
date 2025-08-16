use clap::{Parser as ClapParser, ValueEnum};
use logos::{Logos, SpannedIter};
use miette::{Diagnostic, NamedSource, SourceSpan};
use parking_lot::RwLock;
use std::iter::Peekable;
use std::path::PathBuf;
use std::sync::LazyLock;
use thiserror::Error;

mod ast;
mod bytecode;
mod compiler;
pub mod heap;
mod parser;
mod vm;
mod borrow_checker;
mod ptr;

pub use crate::bytecode::{Chunk, Opcode, Value};
pub use crate::compiler::compile::Compiler;
use crate::parser::LanguageToken;
pub use crate::vm::VM;

pub use crate::ast::Program;
pub use crate::parser::{Parser, ParserError};

#[derive(ClapParser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct PaperCompilerArgs {
    /// Path to the .ppr file to lex
    #[arg(short, long, default_value = "main.p")]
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
                let mut next_indent = 0;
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

// /// Processes the raw token stream to handle newlines and indentation.
// /// This function is responsible for inserting `Indent` and `Dedent` tokens.
// fn process_indentation(
//     lexer: Peekable<SpannedIter<PaperToken>>,
//     source: &str,
//     file_name: &str,
// ) -> miette::Result<Vec<(PaperToken, SourceSpan)>, IndentationError> {
//     let mut processed_tokens = Vec::new();
//     let mut indent_stack: Vec<usize> = vec![0]; // Stack to keep track of indent levels
//     let mut tokens = lexer.peekable();
//
//     while let Some((token_result, span)) = tokens.next() {
//         if let Ok(PaperToken::Newline) = token_result {
//             // Consume all consecutive newlines to handle blank lines.
//             // The original `span` is kept to mark the position where indentation is decided.
//             while let Some((Ok(PaperToken::Newline), _)) = tokens.peek() {
//                 tokens.next();
//             }
//
//             // If we've reached the end of the file, we're done with this loop iteration.
//             if tokens.peek().is_none() {
//                 break;
//             }
//
//             // --- THE ROBUST FIX ---
//             // We get the character offset of the *next* token to appear in the stream.
//             let next_token_span = &tokens.peek().unwrap().1;
//             let offset = next_token_span.start;
//
//             // Using the source string and the token's offset, we find the beginning of its line.
//             // This is foolproof and does not rely on a separate, out-of-sync line counter.
//             let line_start_offset = source[..offset].rfind('\n').map_or(0, |i| i + 1);
//
//             // The indentation is the number of whitespace characters from the line start
//             // to the beginning of the next token.
//             let current_indent = source[line_start_offset..offset]
//                 .chars()
//                 .take_while(|&c| c.is_whitespace())
//                 .count();
//
//             let last_indent = *indent_stack.last().unwrap();
//
//             // We use the original newline's span for any new Indent/Dedent token,
//             // as this is the logical point where the block structure changes.
//             let new_span = (span.start, 1).into();
//
//             if current_indent > last_indent {
//                 indent_stack.push(current_indent);
//                 processed_tokens.push((PaperToken::Indent, new_span));
//             } else if current_indent < last_indent {
//                 while current_indent < *indent_stack.last().unwrap() {
//                     indent_stack.pop();
//                     processed_tokens.push((PaperToken::Dedent, new_span));
//                 }
//                 if current_indent != *indent_stack.last().unwrap() {
//                     // This error now points precisely to the mis-indented whitespace
//                     let error_span = (line_start_offset, current_indent).into();
//                     return Err(IndentationError::InconsistentIndentation {
//                         src: NamedSource::new(file_name, source.to_string()),
//                         span: error_span,
//                     });
//                 }
//             }
//             // If indent is the same, do nothing.
//         } else if let Ok(token) = token_result {
//             processed_tokens.push((token.clone(), span.into()));
//         } else {
//             // Handle lexer errors (e.g., invalid tokens)
//             // You can propagate the original LexerError here if needed
//         }
//     }
//
//     // At the end of the file, dedent all remaining blocks
//     let final_span = if let Some((_, s)) = processed_tokens.last() {
//         *s
//     } else {
//         (0, 0).into()
//     };
//     while indent_stack.len() > 1 {
//         indent_stack.pop();
//         processed_tokens.push((PaperToken::Dedent, final_span));
//     }
//
//     Ok(processed_tokens)
// }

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
