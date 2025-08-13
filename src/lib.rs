use logos::{Logos, SpannedIter};
use miette::{Diagnostic, SourceSpan};
use thiserror::Error;

mod ast;
mod bytecode;
mod compiler;
mod parser;
mod vm;

pub use crate::bytecode::{Chunk, Opcode, Value};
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
    #[diagnostic(help("This character or sequence of characters does not form a valid token."))]
    InvalidToken {
        #[label("Invalid token here")]
        span: SourceSpan,
    },
}

pub fn lex(input: &str) -> Result<Vec<(PaperToken, SourceSpan)>, LexerError> {
    let mut tokens = Vec::new();
    let lexer: SpannedIter<PaperToken> = PaperToken::lexer(input).spanned();

    for (token_result, span) in lexer {
        match token_result {
            Ok(paper_token) => tokens.push((paper_token, span.into())),
            Err(_) => {
                return Err(LexerError::InvalidToken { span: span.into() });
            }
        }
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn lexer() {
        println!("running lexer");
        let input = fs::read_to_string("/home/dirtneck/dev/paper_lang/main.ppr")
            .expect("Failed to read example.ppr");
        let tokens = lex(&input).expect("lexing failed");

        assert_eq!(
            tokens,
            vec![
                (PaperToken::Let, SourceSpan::from((0, 3))),
                (
                    PaperToken::Ident("hello".to_string()),
                    SourceSpan::from((4, 5))
                ),
                (PaperToken::Assign, SourceSpan::from((10, 1))),
                (
                    PaperToken::String("world".to_string()),
                    SourceSpan::from((12, 7))
                ),
                (PaperToken::Semicolon, SourceSpan::from((19, 1))),
            ]
        );
    }
}
