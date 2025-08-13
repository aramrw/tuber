use miette::{Diagnostic, SourceSpan};
use thiserror::Error;

use crate::ast::{
    BinaryExpression, BinaryOperator, Expression, Identifier, LetStatement, NumberLiteral, Program,
    Statement,
};
use crate::PaperToken;

pub struct Parser<'a> {
    tokens: &'a [(PaperToken, SourceSpan)],
    current: usize,
}

#[derive(Error, Debug, Diagnostic)]
#[error("Parsing error")]
#[diagnostic(code(paper::parser::error))]
pub enum ParserError {
    #[error("Unexpected token: {found:?}, expected {expected:?}")]
    #[diagnostic(help("The parser encountered a token it didn't expect."))]
    UnexpectedToken {
        found: PaperToken,
        expected: Option<PaperToken>,
        #[label("Unexpected token here")]
        span: SourceSpan,
    },
    #[error("Expected an identifier")]
    #[diagnostic(help("Expected an identifier after 'let'."))]
    ExpectedIdentifier {
        #[label("Expected identifier here")]
        span: SourceSpan,
    },
    #[error("Expected an expression")]
    #[diagnostic(help("Expected an expression after '='"))]
    ExpectedExpression {
        #[label("Expected expression here")]
        span: SourceSpan,
    },
    #[error("Expected a semicolon")]
    #[diagnostic(help("Statements must be terminated with a semicolon."))]
    ExpectedSemicolon {
        #[label("Expected semicolon here")]
        span: SourceSpan,
    },
    #[error("Invalid number literal")]
    #[diagnostic(help("The number literal could not be parsed."))]
    InvalidNumberLiteral {
        #[label("Invalid number literal here")]
        span: SourceSpan,
    },
    #[error("Unexpected end of input")]
    #[diagnostic(help("The parser reached the end of the file unexpectedly."))]
    UnexpectedEndOfInput {
        #[label("Unexpected end of input here")]
        span: SourceSpan,
    },
}

impl<'a> Parser<'a> {
    pub fn new(tokens: &'a [(PaperToken, SourceSpan)]) -> Self {
        Parser {
            tokens,
            current: 0,
        }
    }

    pub fn parse_program(&mut self) -> miette::Result<Program, ParserError> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            statements.push(self.parse_statement()?);
        }
        Ok(Program { statements })
    }

    fn parse_statement(&mut self) -> miette::Result<Statement, ParserError> {
        match self.peek() {
            Some((PaperToken::Let, _)) => Ok(Statement::Let(self.parse_let_statement()?)),
            _ => Ok(Statement::Expression(self.parse_expression()?)),
        }
    }

    fn parse_let_statement(&mut self) -> miette::Result<LetStatement, ParserError> {
        let (let_token, let_span) = self.expect(PaperToken::Let)?;

        let (name_token, name_span) = self.expect_identifier()?;
        let name = Identifier {
            name: match name_token {
                PaperToken::Ident(s) => s.clone(),
                _ => unreachable!(), 
            },
            span: *name_span,
        };

        self.expect(PaperToken::Assign)?;

        let value = self.parse_expression()?;
        let value_span = value.span();

        self.expect(PaperToken::Semicolon)?;

        Ok(LetStatement {
            name,
            value,
            span: combine_spans(let_span, value_span),
        })
    }

    fn parse_expression(&mut self) -> miette::Result<Expression, ParserError> {
        self.parse_binary_expression()
    }

    fn parse_binary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_primary_expression()?;

        while let Some((PaperToken::Plus, _op_span)) = self.peek() {
            let operator = match self.advance() {
                Some((PaperToken::Plus, _)) => BinaryOperator::Plus,
                _ => unreachable!(), // Handled by peek
            };
            let right = self.parse_primary_expression()?;
            let span = combine_spans(expr.span(), right.span());
            expr = Expression::Binary(BinaryExpression {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
                span,
            });
        }
        Ok(expr)
    }

    fn parse_primary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let current_span_for_error = self.current_span();
        let (token, span) = self.advance().ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span_for_error })?;

        match token {
            PaperToken::Number(value) => Ok(Expression::NumberLiteral(NumberLiteral { value: *value, span: *span })),
            PaperToken::Ident(name) => Ok(Expression::Identifier(Identifier { name: name.clone(), span: *span })),
            _ => Err(ParserError::UnexpectedToken { found: token.clone(), expected: None, span: *span }),
        }
    }

    fn peek(&self) -> Option<&(PaperToken, SourceSpan)> {
        self.tokens.get(self.current)
    }

    fn advance(&mut self) -> Option<&(PaperToken, SourceSpan)> {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.tokens.get(self.current - 1)
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.tokens.len()
    }

    fn expect(&mut self, expected_token: PaperToken) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self.advance().ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span_for_error })?;
        if next_token_tuple.0 == expected_token {
            Ok((next_token_tuple.0.clone(), next_token_tuple.1))
        } else {
            Err(ParserError::UnexpectedToken { found: next_token_tuple.0.clone(), expected: Some(expected_token), span: next_token_tuple.1 })
        }
    }

    fn expect_identifier(&mut self) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self.advance().ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span_for_error })?;
        match next_token_tuple.0 {
            PaperToken::Ident(_) => Ok((next_token_tuple.0.clone(), next_token_tuple.1)),
            _ => Err(ParserError::ExpectedIdentifier { span: next_token_tuple.1 }),
        }
    }

    fn current_span(&self) -> SourceSpan {
        if self.tokens.is_empty() {
            SourceSpan::from((0, 0)) // Default span if no tokens at all
        } else if self.is_at_end() {
            self.tokens.last().unwrap().1 // Span of the last token
        } else {
            self.tokens[self.current].1 // Span of the current token
        }
    }
}

impl Expression {
    fn span(&self) -> SourceSpan {
        match self {
            Expression::Binary(expr) => expr.span,
            Expression::Identifier(ident) => ident.span,
            Expression::NumberLiteral(num) => num.span,
        }
    }
}

fn combine_spans(span1: SourceSpan, span2: SourceSpan) -> SourceSpan {
    let start = span1.offset();
    let end = span2.offset() + span2.len();
    SourceSpan::from((start, end - start))
}

    fn parse_expression(&mut self) -> miette::Result<Expression, ParserError> {
        self.parse_binary_expression()
    }

    fn parse_binary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_primary_expression()?;

        while let Some((PaperToken::Plus, _op_span)) = self.peek() {
            let operator = match self.advance() {
                Some((PaperToken::Plus, _)) => BinaryOperator::Plus,
                _ => unreachable!(), // Handled by peek
            };
            let right = self.parse_primary_expression()?;
            let span = combine_spans(expr.span(), right.span());
            expr = Expression::Binary(BinaryExpression {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
                span,
            });
        }
        Ok(expr)
    }

    fn parse_primary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let current_span_for_error = self.current_span();
        let (token, span) = self.advance().ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span_for_error })?;

        match token {
            PaperToken::Number(value) => Ok(Expression::NumberLiteral(NumberLiteral { value: *value, span: *span })),
            PaperToken::Ident(name) => Ok(Expression::Identifier(Identifier { name: name.clone(), span: *span })),
            _ => Err(ParserError::UnexpectedToken { found: token.clone(), expected: None, span: *span }),
        }
    }

    fn peek(&self) -> Option<&(PaperToken, SourceSpan)> {
        self.tokens.get(self.current)
    }

    fn advance(&mut self) -> Option<&(PaperToken, SourceSpan)> {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.tokens.get(self.current - 1)
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.tokens.len()
    }

    fn expect(&mut self, expected_token: PaperToken) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self.advance().ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span_for_error })?;
        if next_token_tuple.0 == expected_token {
            Ok((next_token_tuple.0.clone(), next_token_tuple.1))
        } else {
            Err(ParserError::UnexpectedToken { found: next_token_tuple.0.clone(), expected: Some(expected_token), span: next_token_tuple.1 })
        }
    }

    fn expect_identifier(&mut self) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self.advance().ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span_for_error })?;
        match next_token_tuple.0 {
            PaperToken::Ident(_) => Ok((next_token_tuple.0.clone(), next_token_tuple.1)),
            _ => Err(ParserError::ExpectedIdentifier { span: next_token_tuple.1 }),
        }
    }

    fn current_span(&self) -> SourceSpan {
        if self.tokens.is_empty() {
            SourceSpan::from((0, 0)) // Default span if no tokens at all
        } else if self.is_at_end() {
            self.tokens.last().unwrap().1 // Span of the last token
        } else {
            self.tokens[self.current].1 // Span of the current token
        }
    }
}

impl Expression {
    fn span(&self) -> SourceSpan {
        match self {
            Expression::Binary(expr) => expr.span,
            Expression::Identifier(ident) => ident.span,
            Expression::NumberLiteral(num) => num.span,
        }
    }
}

fn combine_spans(span1: SourceSpan, span2: SourceSpan) -> SourceSpan {
    let start = span1.offset();
    let end = span2.offset() + span2.len();
    SourceSpan::from((start, end - start))
}
