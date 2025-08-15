use logos::{Logos, SpannedIter};
use miette::{Diagnostic, NamedSource, SourceSpan};
use parking_lot::RwLock;
use std::iter::Peekable;
use std::sync::LazyLock;
use thiserror::Error;

mod ast;
mod bytecode;
mod parser;
mod vm;
mod compiler;
mod heap;

pub use crate::bytecode::{Chunk, Opcode, Value};
pub use crate::compiler::compile::Compiler;
use crate::parser::PaperToken;
pub use crate::vm::VM;

pub use crate::ast::Program;
pub use crate::parser::{PaperParser, ParserError};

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
    lexer: Peekable<SpannedIter<PaperToken>>,
    source: &str,
    file_name: &str,
) -> miette::Result<Vec<(PaperToken, SourceSpan)>, IndentationError> {
    let mut processed_tokens = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0]; // Stack to keep track of indent levels
    let source_lines: Vec<&str> = source.lines().collect();
    let mut line_num = 0;

    let mut tokens = lexer.peekable();

    while let Some((token_result, span)) = tokens.next() {
        if let Ok(PaperToken::Newline) = token_result {
            // Look at the next line to determine indent/dedent
            line_num += 1;
            while let Some((Ok(PaperToken::Newline), _)) = tokens.peek() {
                // Consume consecutive blank lines
                tokens.next();
                line_num += 1;
            }

            if tokens.peek().is_none() {
                // End of file
                break;
            }

            let next_line = source_lines.get(line_num).unwrap_or(&"");
            let current_indent = next_line.chars().take_while(|&c| c == ' ').count();
            let last_indent = *indent_stack.last().unwrap();

            // *** THIS IS THE FIX ***
            // `span` from `logos` is a Range, so we use `.start` to get the offset.
            let new_span = (span.start, 1).into();

            if current_indent > last_indent {
                indent_stack.push(current_indent);
                processed_tokens.push((PaperToken::Indent, new_span));
            } else if current_indent < last_indent {
                while current_indent < *indent_stack.last().unwrap() {
                    indent_stack.pop();
                    processed_tokens.push((PaperToken::Dedent, new_span));
                }
                if current_indent != *indent_stack.last().unwrap() {
                    return Err(IndentationError::InconsistentIndentation {
                        src: NamedSource::new(file_name, source.to_string()),
                        span: new_span,
                    });
                }
            }
            // If indent is the same, do nothing.
        } else if let Ok(token) = token_result {
            processed_tokens.push((token.clone(), span.into()));
        } else {
            // Handle lexer errors (e.g., invalid tokens)
            // You can propagate the original LexerError here if needed
        }
    }

    // At the end of the file, dedent all remaining blocks
    let final_span = if let Some((_, s)) = processed_tokens.last() {
        *s
    } else {
        (0, 0).into()
    };
    while indent_stack.len() > 1 {
        indent_stack.pop();
        processed_tokens.push((PaperToken::Dedent, final_span));
    }

    Ok(processed_tokens)
}

pub fn lex(input: &str, file_name: &str) -> miette::Result<Vec<(PaperToken, SourceSpan)>> {
    let lexer = PaperToken::lexer(input).spanned().peekable();

    // The process_indentation function now returns a Result, so we use `?`
    let tokens = process_indentation(lexer, input, file_name)?;

    // Filter out Newline tokens as the parser doesn't need them anymore
    let final_tokens = tokens
        .into_iter()
        .filter(|(tok, _)| *tok != PaperToken::Newline)
        .collect();

    Ok(final_tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
}
