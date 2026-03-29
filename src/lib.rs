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
//mod ptr;
mod vm;

pub use crate::bytecode::{Chunk, Opcode, Value};
pub use crate::compiler::compile::Compiler;
use crate::parser::LanguageToken;
pub use crate::vm::vm::VM;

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

/// processes raw token stream to handle newlines and indentation.
/// This function is responsible for inserting `Indent` and `Dedent` tokens.
fn process_indentation(
    mut lexer: Peekable<SpannedIter<LanguageToken>>,
    source: &str,
    file_name: &str,
) -> miette::Result<Vec<(LanguageToken, SourceSpan)>, IndentationError> {
    let mut processed_tokens = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut line_has_tokens = false;
    const TAB_WIDTH: usize = 4;

    while let Some((token_result, span)) = lexer.next() {
        let token = match token_result {
            Ok(t) => t,
            Err(_) => {
                let src = NamedSource::new(file_name, source.to_string());
                return Err(IndentationError::InconsistentIndentation {
                    src,
                    span: span.into(),
                });
            }
        };

        if token == LanguageToken::Newline {
            // we only process indentation at the end of a line that contained actual tokens.
            if line_has_tokens {
                // peek ahead to find the start of the next non-empty line.
                let mut next_indent = 0;
                let mut next_span = span; // Default to current span

                // skip any number of blank lines
                while let Some((Ok(LanguageToken::Newline), _)) = lexer.peek() {
                    lexer.next();
                }

                // now, peek at the first token of the next meaningful line.
                if let Some((_, span_after_newlines)) = lexer.peek() {
                    let offset = span_after_newlines.start;
                    let line_start_offset = source[..offset].rfind('\n').map_or(0, |i| i + 1);
                    next_span = span_after_newlines.clone();

                    let indent_str = &source[line_start_offset..offset];
                    let mut visual_indent = 0;
                    for ch in indent_str.chars() {
                        match ch {
                            ' ' => visual_indent += 1,
                            '\t' => visual_indent += TAB_WIDTH,
                            _ => {}
                        }
                    }
                    next_indent = visual_indent;
                }

                let last_indent = *indent_stack.last().unwrap();
                let new_span = (next_span.start, 0).into();

                if next_indent > last_indent {
                    // --- INDENT ---
                    indent_stack.push(next_indent);
                    processed_tokens.push((LanguageToken::Indent, new_span));
                } else {
                    // --- DEDENT or SAMEDENT ---
                    while next_indent < *indent_stack.last().unwrap() {
                        indent_stack.pop();
                        processed_tokens.push((LanguageToken::Dedent, new_span));
                    }
                    // After dedenting, check if the final level is valid.
                    if next_indent != *indent_stack.last().unwrap() {
                        return Err(IndentationError::InconsistentIndentation {
                            src: NamedSource::new(file_name, source.to_string()),
                            span: new_span,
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

    // --- Final Dedents at End of File ---
    let final_span = if let Some((_, s)) = processed_tokens.last() {
        (s.offset() + s.len(), 0).into()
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
