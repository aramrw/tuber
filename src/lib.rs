use logos::{Logos, SpannedIter};
use miette::{Diagnostic, SourceSpan};
use thiserror::Error;

mod ast;
mod parser;

pub use crate::ast::Program;
pub use crate::parser::{Parser, ParserError};

/// Tokens reserved for the compiler
#[derive(Logos, Debug, PartialEq, Clone)]
#[logos(skip r"[ \t\n\f\r]+")] 
pub enum PaperToken {


    /// Defines something new
    #[token("let")]
    Let,

    #[token("=")]
    Assign,

    #[token("+")]
    Plus,

    #[token(";")]
    Semicolon,

    #[regex("[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string())]
    Ident(String),

    #[regex("[0-9]+", |lex| lex.slice().parse().ok())]
    Number(i64),
}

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
                return Err(LexerError::InvalidToken {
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
                (PaperToken::Ident("x".to_string()), SourceSpan::from((4, 1))),
                (PaperToken::Assign, SourceSpan::from((6, 1))),
                (PaperToken::Number(10), SourceSpan::from((8, 2))),
                (PaperToken::Plus, SourceSpan::from((11, 1))),
                (PaperToken::Number(20), SourceSpan::from((13, 2))),
                (PaperToken::Semicolon, SourceSpan::from((15, 1))),
                (PaperToken::Let, SourceSpan::from((17, 3))),
                (PaperToken::Ident("y".to_string()), SourceSpan::from((21, 1))),
                (PaperToken::Assign, SourceSpan::from((23, 1))),
                (PaperToken::Ident("x".to_string()), SourceSpan::from((25, 1))),
                (PaperToken::Semicolon, SourceSpan::from((26, 1))),
            ]
        );
    }
}

