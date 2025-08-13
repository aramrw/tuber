use logos::{Logos, SpannedIter};
use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

mod ast;
mod bytecode;
mod compiler;
mod parser;
mod vm;

pub use crate::bytecode::{Chunk, Opcode, PrimitiveValue};
pub use crate::compiler::Compiler;
use crate::parser::PaperToken;
pub use crate::vm::VM;

pub use crate::ast::Program;
pub use crate::parser::{PaperParser, ParserError};

#[derive(Error, Debug, Diagnostic)]
#[error("Lexing error")]
#[diagnostic(code(paper::lexer::error))]
pub enum LexerError {
    #[error("Invalid token")]
    #[diagnostic(help("chars/char sequence does not form a known language token."))]
    InvalidToken {
        // This tells miette where to get the code snippet from
        #[source_code]
        src: NamedSource<String>,

        #[label("Invalid token here")]
        span: SourceSpan,

        // This field is no longer needed since NamedSource holds the filename.
        // You can remove it.
        // file_name: String,
    },
}

pub fn lex(input: &str, file_name: &str) -> Result<Vec<(PaperToken, SourceSpan)>, LexerError> {
    let mut tokens = Vec::new();
    let lexer: SpannedIter<PaperToken> = PaperToken::lexer(input).spanned();

    for (token_result, span) in lexer {
        match token_result {
            Ok(paper_token) => tokens.push((paper_token, span.into())),
            Err(_) => {
                // Change this part to include the new `src` field
                return Err(LexerError::InvalidToken {
                    src: NamedSource::new(file_name, input.to_string()),
                    span: span.into(),
                });
            }
        }
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
}
