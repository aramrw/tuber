use miette::{Diagnostic, SourceSpan};
use thiserror::Error;

use crate::PaperToken;
use crate::ast::{
    BinaryExpression, BinaryOperator, Expression, FunctionCallExpression, Identifier, LetStatement,
    LoopStatement, NumberLiteral, Program, ReturnStatement, Statement, StringLiteral,
};

pub struct PaperParser<'a> {
    tokens: &'a [(PaperToken, SourceSpan)],
    current: usize,
}

impl Statement {
    fn span(&self) -> SourceSpan {
        match self {
            Statement::Let(exp) => exp.span,
            Statement::Expression(exp) => exp.span(),
            Statement::Loop(exp) => exp.span,
            Statement::Return(exp) => exp.span,
        }
    }
}

#[derive(Error, Debug, Diagnostic)]
#[error("Parsing error")]
#[diagnostic(code(paper::parser::error))]
pub enum ParserError {
    #[error("Unexpected token: {found:?}")]
    #[diagnostic(help("The parser encountered a token it didn't expect. {expected_msg}"))]
    UnexpectedToken {
        found: PaperToken,
        expected: Option<PaperToken>,
        expected_msg: String,
        #[label("Unexpected token here")]
        span: SourceSpan,
    },
    #[error("Expected an identifier, but found {found:?}")]
    #[diagnostic(help("Expected an identifier after 'let'. For example: 'let myVar = 10;'"))]
    ExpectedIdentifier {
        found: PaperToken,
        #[label("Expected identifier here")]
        span: SourceSpan,
    },
    #[error("Expected an expression, but found {found:?}")]
    #[diagnostic(help("Expected an expression after '='. For example: 'let x = 10;'"))]
    ExpectedExpression {
        found: PaperToken,
        #[label("Expected expression here")]
        span: SourceSpan,
    },
    #[error("Expected a semicolon, but found {found:?}")]
    #[diagnostic(help(
        "Statements must be terminated with a semicolon. Try adding a ';' at the end of the statement."
    ))]
    ExpectedSemicolon {
        found: PaperToken,
        #[label("Expected semicolon here")]
        span: SourceSpan,
    },
    #[error("Invalid number literal")]
    #[diagnostic(help("The number literal could not be parsed."))]
    InvalidNumberLiteral {
        #[label("Invalid number literal here")]
        span: SourceSpan,
    },
    #[error("Unexpected end of input. The file ended unexpectedly.")]
    #[diagnostic(help(
        "The parser reached the end of the file unexpectedly. This might mean a statement or expression is incomplete."
    ))]
    UnexpectedEndOfInput {
        #[label("Unexpected end of input here")]
        span: SourceSpan,
    },
}

impl<'a> PaperParser<'a> {
    pub fn new(tokens: &'a [(PaperToken, SourceSpan)]) -> Self {
        PaperParser { tokens, current: 0 }
    }

    pub fn parse_program(&mut self) -> miette::Result<Program, ParserError> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            statements.push(self.parse_statement()?);
        }
        Ok(Program { statements })
    }

    fn parse_return_statement(&mut self) -> miette::Result<ReturnStatement, ParserError> {
        let (_, start_span) = self.expect(PaperToken::Return)?;
        let mut value = None;

        // If the next token is not a semicolon, we have a return value.
        if !self
            .peek()
            .map_or(false, |(t, _)| *t == PaperToken::Semicolon)
        {
            value = Some(self.parse_expression()?);
        }

        let (_, end_span) = self.expect(PaperToken::Semicolon)?;

        Ok(ReturnStatement {
            value,
            span: combine_spans(start_span, end_span),
        })
    }

    fn parse_loop_statement(&mut self) -> miette::Result<LoopStatement, ParserError> {
        // Consume the 'loop' keyword
        let (_, loop_span) = self.expect(PaperToken::Loop)?;

        // Expect an opening brace '{'
        self.expect(PaperToken::LeftBrace)?;

        let mut body = Vec::new();
        // Loop and parse statements until we see a closing brace '}'
        while !self
            .peek()
            .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
        {
            body.push(self.parse_statement()?);
        }

        // Expect the closing brace '}'
        let (_, end_span) = self.expect(PaperToken::RightBrace)?;

        Ok(LoopStatement {
            body, // The Vec of statements
            span: combine_spans(loop_span, end_span),
        })
    }

    fn parse_statement(&mut self) -> miette::Result<Statement, ParserError> {
        match self.peek() {
            Some((PaperToken::Let, _)) => Ok(Statement::Let(self.parse_let_statement()?)),
            Some((PaperToken::Loop, _)) => Ok(Statement::Loop(self.parse_loop_statement()?)),
            Some((PaperToken::Return, _)) => Ok(Statement::Return(self.parse_return_statement()?)),
            _ => {
                // This is the part that needs to change.
                // 1. Parse any valid expression.
                let expr = self.parse_expression()?;
                // 2. After the expression, require a semicolon to end the statement.
                self.expect(PaperToken::Semicolon)?;
                // 3. Wrap it in a Statement::Expression.
                Ok(Statement::Expression(expr))
            }
        }
    }

    fn parse_let_statement(&mut self) -> miette::Result<LetStatement, ParserError> {
        let (_, let_span): (PaperToken, SourceSpan) = self.expect(PaperToken::Let)?;

        let (name_token, name_span) = self.expect_identifier()?;
        let name = Identifier {
            name: match name_token {
                PaperToken::Ident(s) => s.clone(),
                _ => unreachable!(),
            },
            span: name_span,
        };

        self.expect(PaperToken::Assign)?;

        let value = self.parse_expression()?;
        let value_span = value.span();

        let current_span_for_error = self.current_span();
        let (semicolon_token, semicolon_span) =
            self.advance()
                .ok_or_else(move || ParserError::UnexpectedEndOfInput {
                    span: current_span_for_error,
                })?;

        if *semicolon_token != PaperToken::Semicolon {
            return Err(ParserError::ExpectedSemicolon {
                found: semicolon_token.clone(),
                span: semicolon_span.clone(),
            });
        }

        Ok(LetStatement {
            name,
            value,
            span: combine_spans(let_span, value_span),
        })
    }

    // fn parse_log_statement(&mut self) -> miette::Result<LogStatement, ParserError> {
    //     let (log_token, log_span) = self.expect(PaperToken::Log)?;
    //
    //     let expression = self.parse_expression()?;
    //     let expression_span = expression.span();
    //
    //     let current_span_for_error = self.current_span();
    //     let (semicolon_token, semicolon_span) =
    //         self.advance()
    //             .ok_or_else(move || ParserError::UnexpectedEndOfInput {
    //                 span: current_span_for_error,
    //             })?;
    //
    //     if *semicolon_token != PaperToken::Semicolon {
    //         return Err(ParserError::ExpectedSemicolon {
    //             found: semicolon_token.clone(),
    //             span: semicolon_span.clone(),
    //         });
    //     }
    //
    //     Ok(LogStatement {
    //         expression,
    //         span: combine_spans(log_span, expression_span),
    //     })
    // }

    fn parse_expression(&mut self) -> miette::Result<Expression, ParserError> {
        self.parse_equality_expression()
    }

    fn parse_equality_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_comparison_expression()?;

        while let Some((PaperToken::EqEq, _op_span)) | Some((PaperToken::BangEq, _op_span)) =
            self.peek()
        {
            let operator = match self.advance() {
                Some((PaperToken::EqEq, _)) => BinaryOperator::EqEq,
                Some((PaperToken::BangEq, _)) => BinaryOperator::BangEq,
                _ => unreachable!(), // Handled by peek
            };
            let right = self.parse_comparison_expression()?;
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

    fn parse_comparison_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_addition_expression()?;

        while let Some((PaperToken::Lt, _op_span)) | Some((PaperToken::Gt, _op_span)) = self.peek()
        {
            let operator = match self.advance() {
                Some((PaperToken::Lt, _)) => BinaryOperator::Lt,
                Some((PaperToken::Gt, _)) => BinaryOperator::Gt,
                _ => unreachable!(), // Handled by peek
            };
            let right = self.parse_addition_expression()?;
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

    fn parse_call_expression(&mut self) -> miette::Result<Expression, ParserError> {
        // First, parse a primary expression, which could be the function's name.
        let mut expr = self.parse_primary_expression()?;

        // After parsing the primary expression, loop as long as we see a '('.
        // This handles chained calls like `func()()`.
        loop {
            if self
                .peek()
                .map_or(false, |(t, _)| *t == PaperToken::LeftParenthesis)
            {
                // If we found a '(', we'll finish parsing the call expression.
                expr = self.finish_call_expression(expr)?;
            } else {
                // If there's no '(', then it wasn't a call. We're done.
                break;
            }
        }

        Ok(expr)
    }

    // You will also need to create this helper function to parse the arguments
    // and build the final FunctionCallExpression AST node.
    fn finish_call_expression(
        &mut self,
        callee: Expression,
    ) -> miette::Result<Expression, ParserError> {
        // 1. We know the last token was an identifier and the current one is '('.
        //    Let's consume the '('.
        self.expect(PaperToken::LeftParenthesis)?;

        let mut arguments = Vec::new();

        // 2. Check if the argument list is empty. If the next token is ')',
        //    there are no arguments.
        if !self
            .peek()
            .map_or(false, |(t, _)| *t == PaperToken::RightParenthesis)
        {
            // 3. If the list is not empty, parse a comma-separated list of expressions.
            loop {
                arguments.push(self.parse_expression()?);

                // After an argument, we expect either a comma or a ')'
                if !self.peek().map_or(false, |(t, _)| *t == PaperToken::Comma) {
                    // If there's no comma, we must be at the end of the list.
                    break;
                }
                // If there was a comma, consume it and loop again for the next argument.
                self.expect(PaperToken::Comma)?;
            }
        }

        // 4. Consume the closing parenthesis. `expect` will error if it's not there.
        let (_, end_span) = self.expect(PaperToken::RightParenthesis)?;

        // 5. Create the final AST node, combining the callee's span with the ')' span.
        let span = combine_spans(callee.span(), end_span);

        Ok(Expression::FunctionCall(FunctionCallExpression {
            callee: Box::new(callee),
            arguments,
            span,
        }))
    }
    fn parse_addition_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_call_expression()?;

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
        let (token, span) =
            self.advance()
                .ok_or_else(move || ParserError::UnexpectedEndOfInput {
                    span: current_span_for_error,
                })?;

        match token {
            PaperToken::Number(value) => Ok(Expression::NumberLiteral(NumberLiteral {
                value: value.clone(),
                span: span.clone(),
            })),
            PaperToken::Ident(name) => Ok(Expression::Identifier(Identifier {
                name: name.clone(),
                span: span.clone(),
            })),
            PaperToken::String(value) => Ok(Expression::StringLiteral(StringLiteral {
                value: value.clone(),
                span: span.clone(),
            })),
            _ => Err(ParserError::UnexpectedToken {
                found: token.clone(),
                expected: None,
                expected_msg: "Expected a number, identifier, or string literal".to_string(),
                span: span.clone(),
            }),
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

    fn expect(
        &mut self,
        expected_token: PaperToken,
    ) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: current_span_for_error,
            })?;
        if next_token_tuple.0 == expected_token {
            Ok((next_token_tuple.0.clone(), next_token_tuple.1))
        } else {
            Err(ParserError::UnexpectedToken {
                found: next_token_tuple.0.clone(),
                expected: None,
                expected_msg: format!("Expected {:?}", expected_token.clone()),
                span: next_token_tuple.1,
            })
        }
    }

    fn expect_identifier(&mut self) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: current_span_for_error,
            })?;
        match next_token_tuple.0 {
            PaperToken::Ident(_) => Ok((next_token_tuple.0.clone(), next_token_tuple.1)),
            _ => Err(ParserError::ExpectedIdentifier {
                found: next_token_tuple.0.clone(),
                span: next_token_tuple.1,
            }),
        }
    }

    fn expect_string_token(&mut self) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        let current_span_for_error = self.current_span();
        let next_token_tuple = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: current_span_for_error,
            })?;
        match next_token_tuple.0 {
            PaperToken::String(_) => Ok((next_token_tuple.0.clone(), next_token_tuple.1)),
            _ => Err(ParserError::UnexpectedToken {
                found: next_token_tuple.0.clone(),
                expected: Some(PaperToken::String("".to_string())),
                expected_msg: "Expected a string literal".to_string(),
                span: next_token_tuple.1,
            }),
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
            Expression::StringLiteral(s) => s.span,
            Expression::FunctionCall(fc) => fc.span,
        }
    }
}

fn combine_spans(span1: SourceSpan, span2: SourceSpan) -> SourceSpan {
    let start = span1.offset();
    let end = span2.offset() + span2.len();
    SourceSpan::from((start, end - start))
}
