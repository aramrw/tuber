use logos::{Logos, SpannedIter, skip};
use miette::SourceSpan;

use crate::ast::{
    AssignmentOperator, AssignmentStatement, BinaryExpression, BinaryOperator, BreakStatement,
    Expression, FunctionCallExpression, GroupedExpression, Identifier, IfStatement, LetStatement,
    LogStatement, LoopStatement, NumberLiteral, Program, ReturnStatement, Statement, StringLiteral,
};

#[derive(Logos, Debug, PartialEq, Clone)]
#[logos(skip(r"[ \t\n\f\r]+"))]
pub enum PaperToken {
    #[token("let")]
    Let,

    // multi-char tokens first
    #[token("==")]
    EqEq,
    #[token("!=")]
    BangEq,
    #[token("+=")]
    PlusAssign,

    // single-char tokens
    #[token("=")]
    Assign,
    #[token("+")]
    Plus,

    #[token("<")]
    Lt,
    #[token(">")]
    Gt,

    #[token(">=")]
    Geq,

    #[token(";")]
    Semicolon,
    #[token("(")]
    LeftParenthesis,
    #[token(")")]
    RightParenthesis,
    #[token(",")]
    Comma,
    #[token("{")]
    LeftBrace,
    #[token("}")]
    RightBrace,
    #[token("loop")]
    Loop,
    #[token("if")]
    If,
    #[token("else")]
    Else,
    #[token("->")]
    Return,

    #[regex(r#""([^"]*)""#, |lex| lex.slice()[1..lex.slice().len() - 1].to_string())]
    String(String),

    #[regex("[0-9]+", |lex| lex.slice().parse().ok())]
    Number(i64),

    #[regex("[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string())]
    Ident(String),

    #[token("break")]
    Break,

    #[token("log")]
    Log,
}

#[derive(thiserror::Error, Debug, miette::Diagnostic)]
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
            Ok(tok) => tokens.push((tok, span.into())),
            Err(_) => return Err(LexerError::InvalidToken { span: span.into() }),
        }
    }
    Ok(tokens)
}

#[derive(thiserror::Error, Debug, miette::Diagnostic)]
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

    #[error("Expected a semicolon, but found {found:?}")]
    #[diagnostic(help("Statements must be terminated with a semicolon."))]
    ExpectedSemicolon {
        found: PaperToken,
        #[label("Expected semicolon here")]
        span: SourceSpan,
    },

    #[error("Unexpected end of input.")]
    #[diagnostic(help("The file ended unexpectedly."))]
    UnexpectedEndOfInput {
        #[label("Unexpected end of input here")]
        span: SourceSpan,
    },
}

pub struct PaperParser<'a> {
    tokens: &'a [(PaperToken, SourceSpan)],
    current: usize,
}

impl<'a> PaperParser<'a> {
    pub fn new(tokens: &'a [(PaperToken, SourceSpan)]) -> Self {
        Self { tokens, current: 0 }
    }

    pub fn parse_program(&mut self) -> miette::Result<Program, ParserError> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            statements.push(self.parse_statement()?);
        }
        Ok(Program { statements })
    }

    fn parse_break_statement(&mut self) -> miette::Result<BreakStatement, ParserError> {
        let (_, start_span) = self.expect(PaperToken::Break)?;
        let (_, end_span) = self.expect(PaperToken::Semicolon)?;

        Ok(BreakStatement {
            span: combine_spans(start_span, end_span),
        })
    }

    fn parse_statement(&mut self) -> miette::Result<Statement, ParserError> {
        match self.peek() {
            Some((PaperToken::Log, _)) => {
                // New logic to handle `log` statements
                let (_, log_span) = self.expect(PaperToken::Log)?;
                let expression = self.parse_expression()?;
                let (_, semi_span) = self.expect(PaperToken::Semicolon)?;
                Ok(Statement::Log(LogStatement {
                    expression,
                    span: combine_spans(log_span, semi_span),
                }))
            }
            Some((PaperToken::Break, _)) => Ok(Statement::Break(self.parse_break_statement()?)),
            Some((PaperToken::Let, _)) => Ok(Statement::Let(self.parse_let_statement()?)),
            Some((PaperToken::Loop, _)) => Ok(Statement::Loop(self.parse_loop_statement()?)),
            Some((PaperToken::Return, _)) => Ok(Statement::Return(self.parse_return_statement()?)),
            Some((PaperToken::If, _)) => Ok(Statement::If(self.parse_if_statement()?)),
            Some((PaperToken::Ident(_), _)) => {
                if let Some((next_tok, _)) = self.tokens.get(self.current + 1) {
                    if *next_tok == PaperToken::Assign || *next_tok == PaperToken::PlusAssign {
                        let (ident_tok, ident_span) = self.advance().cloned().unwrap();
                        let name = match ident_tok {
                            PaperToken::Ident(s) => s.clone(),
                            _ => unreachable!(),
                        };
                        let ident = Identifier {
                            name,
                            span: ident_span.clone(),
                        };
                        let assignment =
                            self.parse_assignment_statement(ident, ident_span.clone())?;
                        return Ok(Statement::Assignment(assignment));
                    }
                }
                let expr = self.parse_expression()?;
                self.expect(PaperToken::Semicolon)?;
                Ok(Statement::Expression(expr))
            }
            _ => {
                let expr = self.parse_expression()?;
                self.expect(PaperToken::Semicolon)?;
                Ok(Statement::Expression(expr))
            }
        }
    }

    // fn parse_assignment_statement(
    //     &mut self,
    //     name: Identifier,
    //     _name_span: SourceSpan,
    // ) -> miette::Result<AssignmentStatement, ParserError> {
    //     let next = self
    //         .advance()
    //         .ok_or_else(|| ParserError::UnexpectedEndOfInput {
    //             span: self.current_span(),
    //         })?;
    //     let op = next.0.clone();
    //     let op_span = next.1;
    //
    //     let operator = match op {
    //         PaperToken::Assign => AssignmentOperator::Assign,
    //         PaperToken::PlusAssign => AssignmentOperator::PlusAssign,
    //         _ => {
    //             return Err(ParserError::UnexpectedToken {
    //                 found: op.clone(),
    //                 expected: None,
    //                 expected_msg: "Expected assignment operator".to_string(),
    //                 span: op_span,
    //             });
    //         }
    //     };
    //
    //     let value = self.parse_expression()?;
    //     let value_span = value.span();
    //     let current_span = self.current_span();
    //
    //     let (semi_tok, semi_span) = self
    //         .advance()
    //         .ok_or_else(|| ParserError::UnexpectedEndOfInput { span: current_span })?;
    //     if *semi_tok != PaperToken::Semicolon {
    //         return Err(ParserError::ExpectedSemicolon {
    //             found: semi_tok.clone(),
    //             span: semi_span.clone(),
    //         });
    //     }
    //
    //     Ok(AssignmentStatement {
    //         name,
    //         operator,
    //         value,
    //         span: combine_spans(value_span, value_span),
    //     })
    // }

    // fn parse_if_statement(&mut self) -> miette::Result<IfStatement, ParserError> {
    //     let (_, if_span) = self.expect(PaperToken::If)?;
    //     // optional parens
    //     if self
    //         .peek()
    //         .map_or(false, |(t, _)| *t == PaperToken::LeftParenthesis)
    //     {
    //         self.expect(PaperToken::LeftParenthesis)?;
    //         let condition = self.parse_expression()?;
    //         let (_, rp_span) = self.expect(PaperToken::RightParenthesis)?;
    //         self.expect(PaperToken::LeftBrace)?;
    //         let mut then_branch = Vec::new();
    //         while !self
    //             .peek()
    //             .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
    //         {
    //             then_branch.push(self.parse_statement()?);
    //         }
    //         let (_, end_span) = self.expect(PaperToken::RightBrace)?;
    //         let else_branch = if self.peek().map_or(false, |(t, _)| *t == PaperToken::Else) {
    //             self.advance();
    //             self.expect(PaperToken::LeftBrace)?;
    //             let mut body = Vec::new();
    //             while !self
    //                 .peek()
    //                 .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
    //             {
    //                 body.push(self.parse_statement()?);
    //             }
    //             let (_, _) = self.expect(PaperToken::RightBrace)?;
    //             Some(body)
    //         } else {
    //             None
    //         };
    //         Ok(IfStatement {
    //             condition,
    //             then_branch,
    //             else_branch,
    //             span: combine_spans(if_span, end_span),
    //         })
    //     } else {
    //         let condition = self.parse_expression()?;
    //         self.expect(PaperToken::LeftBrace)?;
    //         let mut then_branch = Vec::new();
    //         while !self
    //             .peek()
    //             .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
    //         {
    //             then_branch.push(self.parse_statement()?);
    //         }
    //         let (_, end_span) = self.expect(PaperToken::RightBrace)?;
    //         Ok(IfStatement {
    //             condition,
    //             then_branch,
    //             else_branch: None,
    //             span: combine_spans(if_span, end_span),
    //         })
    //     }
    // }

    fn parse_return_statement(&mut self) -> miette::Result<ReturnStatement, ParserError> {
        let (_, start_span) = self.expect(PaperToken::Return)?;
        let mut value = None;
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
        let (_, loop_span) = self.expect(PaperToken::Loop)?;
        self.expect(PaperToken::LeftBrace)?;
        let mut body = Vec::new();
        while !self
            .peek()
            .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
        {
            body.push(self.parse_statement()?);
        }
        let (_, end_span) = self.expect(PaperToken::RightBrace)?;
        Ok(LoopStatement {
            body,
            span: combine_spans(loop_span, end_span),
        })
    }

    fn parse_let_statement(&mut self) -> miette::Result<LetStatement, ParserError> {
        let (_, let_span) = self.expect(PaperToken::Let)?;
        let (name_tok, name_span) = self.expect_identifier()?;
        let name = match name_tok {
            PaperToken::Ident(s) => s.clone(),
            _ => unreachable!(),
        };
        let ident = Identifier {
            name,
            span: name_span,
        };
        self.expect(PaperToken::Assign)?;
        let value = self.parse_expression()?;
        let value_span = value.span();

        let span_before_advance = self.current_span();
        let (semi_tok, semi_span) =
            self.advance()
                .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                    span: span_before_advance,
                })?;
        if *semi_tok != PaperToken::Semicolon {
            return Err(ParserError::ExpectedSemicolon {
                found: semi_tok.clone(),
                span: *semi_span,
            });
        }

        Ok(LetStatement {
            name: ident,
            value,
            span: combine_spans(let_span, *semi_span),
        })
    }

    // Corrected function
    fn expect(
        &mut self,
        expected: PaperToken,
    ) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        // --- FIX for E0502 ---
        let span_before_advance = self.current_span(); // Get span before mutable borrow
        let next = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance, // Use the stored span
            })?;
        // --- END FIX ---

        if next.0 == expected {
            Ok((next.0.clone(), next.1))
        } else {
            Err(ParserError::UnexpectedToken {
                found: next.0.clone(),
                expected: None,
                expected_msg: format!("Expected {:?}", expected),
                span: next.1,
            })
        }
    }

    // Corrected function
    fn expect_identifier(&mut self) -> miette::Result<(PaperToken, SourceSpan), ParserError> {
        // --- FIX for E0502 ---
        let span_before_advance = self.current_span(); // Get span before mutable borrow
        let next = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance, // Use the stored span
            })?;
        // --- END FIX ---

        match next.0 {
            PaperToken::Ident(_) => Ok((next.0.clone(), next.1)),
            _ => Err(ParserError::ExpectedIdentifier {
                found: next.0.clone(),
                span: next.1,
            }),
        }
    }

    // fn parse_statement(&mut self) -> miette::Result<Statement, ParserError> {
    //     match self.peek() {
    //         Some((PaperToken::Let, _)) => Ok(Statement::Let(self.parse_let_statement()?)),
    //         Some((PaperToken::Loop, _)) => Ok(Statement::Loop(self.parse_loop_statement()?)),
    //         Some((PaperToken::Return, _)) => Ok(Statement::Return(self.parse_return_statement()?)),
    //         Some((PaperToken::If, _)) => Ok(Statement::If(self.parse_if_statement()?)),
    //         Some((PaperToken::Ident(_), _)) => {
    //             if let Some((next_tok, _)) = self.tokens.get(self.current + 1) {
    //                 if *next_tok == PaperToken::Assign || *next_tok == PaperToken::PlusAssign {
    //                     let (ident_tok, ident_span) = self.advance().unwrap();
    //                     let name = match ident_tok {
    //                         PaperToken::Ident(s) => s.clone(),
    //                         _ => unreachable!(),
    //                     };
    //
    //                     // --- FIX for E0308 ---
    //                     let ident = Identifier {
    //                         name,
    //                         span: *ident_span, // Dereference here
    //                     };
    //                     let assignment = self.parse_assignment_statement(ident, *ident_span)?; // And here
    //                     // --- END FIX ---
    //
    //                     return Ok(Statement::Assignment(assignment));
    //                 }
    //             }
    //             let expr = self.parse_expression()?;
    //             self.expect(PaperToken::Semicolon)?;
    //             Ok(Statement::Expression(expr))
    //         }
    //         _ => {
    //             let expr = self.parse_expression()?;
    //             self.expect(PaperToken::Semicolon)?;
    //             Ok(Statement::Expression(expr))
    //         }
    //     }
    // }

    // Corrected function
    fn parse_assignment_statement(
        &mut self,
        name: Identifier,
        _name_span: SourceSpan,
    ) -> miette::Result<AssignmentStatement, ParserError> {
        let span_before_advance = self.current_span();
        let next = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance,
            })?;
        let op = next.0.clone();
        let op_span = next.1;

        let operator = match op {
            PaperToken::Assign => AssignmentOperator::Assign,
            PaperToken::PlusAssign => AssignmentOperator::PlusAssign,
            _ => {
                return Err(ParserError::UnexpectedToken {
                    found: op.clone(),
                    expected: None,
                    expected_msg: "Expected assignment operator".to_string(),
                    span: op_span,
                });
            }
        };

        let value = self.parse_expression()?;
        let value_span = value.span();

        // --- FIX for E0502 and E0308 ---
        let span_before_advance = self.current_span(); // Hoist span
        let (semi_tok, semi_span) =
            self.advance()
                .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                    span: span_before_advance,
                })?;
        if *semi_tok != PaperToken::Semicolon {
            return Err(ParserError::ExpectedSemicolon {
                found: semi_tok.clone(),
                span: *semi_span, // Dereference here
            });
        }
        // --- END FIX ---

        Ok(AssignmentStatement {
            name: name.clone(),
            operator,
            value,
            // The span for an assignment probably should cover the whole thing
            span: combine_spans(name.span, *semi_span),
        })
    }

    // Corrected function
    fn parse_if_statement(&mut self) -> miette::Result<IfStatement, ParserError> {
        let (_, if_span) = self.expect(PaperToken::If)?;
        // optional parens
        if self
            .peek()
            .map_or(false, |(t, _)| *t == PaperToken::LeftParenthesis)
        {
            self.expect(PaperToken::LeftParenthesis)?;
            let condition = self.parse_expression()?;

            // --- FIX for unused variable ---
            let (_, _rp_span) = self.expect(PaperToken::RightParenthesis)?; // Use underscore
            // --- END FIX ---

            self.expect(PaperToken::LeftBrace)?;
            let mut then_branch = Vec::new();
            while !self
                .peek()
                // This condition is tricky. A missing `}` would loop forever.
                // Let's check for RightBrace OR end of input.
                .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
                && !self.is_at_end()
            {
                then_branch.push(self.parse_statement()?);
            }
            let (_, end_span) = self.expect(PaperToken::RightBrace)?;
            let else_branch = if self.peek().map_or(false, |(t, _)| *t == PaperToken::Else) {
                self.advance();
                self.expect(PaperToken::LeftBrace)?;
                let mut body = Vec::new();
                while !self
                    .peek()
                    .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
                    && !self.is_at_end()
                {
                    body.push(self.parse_statement()?);
                }
                let (_, _) = self.expect(PaperToken::RightBrace)?;
                Some(body)
            } else {
                None
            };
            Ok(IfStatement {
                condition,
                then_branch,
                else_branch,
                span: combine_spans(if_span, end_span),
            })
        } else {
            let condition = self.parse_expression()?;
            self.expect(PaperToken::LeftBrace)?;
            let mut then_branch = Vec::new();
            while !self
                .peek()
                .map_or(true, |(t, _)| *t == PaperToken::RightBrace)
                && !self.is_at_end()
            {
                then_branch.push(self.parse_statement()?);
            }
            let (_, end_span) = self.expect(PaperToken::RightBrace)?;
            Ok(IfStatement {
                condition,
                then_branch,
                else_branch: None,
                span: combine_spans(if_span, end_span),
            })
        }
    }

    fn parse_expression(&mut self) -> miette::Result<Expression, ParserError> {
        self.parse_equality_expression()
    }

    fn parse_equality_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_comparison_expression()?;
        loop {
            if let Some((PaperToken::EqEq, _)) = self.peek() {
                self.advance();
                let right = self.parse_comparison_expression()?;
                let span = combine_spans(expr.span(), right.span());
                expr = Expression::Binary(BinaryExpression {
                    left: Box::new(expr),
                    operator: BinaryOperator::EqEq,
                    right: Box::new(right),
                    span,
                });
                continue;
            } else if let Some((PaperToken::BangEq, _)) = self.peek() {
                self.advance();
                let right = self.parse_comparison_expression()?;
                let span = combine_spans(expr.span(), right.span());
                expr = Expression::Binary(BinaryExpression {
                    left: Box::new(expr),
                    operator: BinaryOperator::BangEq,
                    right: Box::new(right),
                    span,
                });
                continue;
            }
            break;
        }
        Ok(expr)
    }

    fn parse_addition_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_call_expression()?;
        loop {
            if let Some((PaperToken::Plus, _)) = self.peek() {
                self.advance();
                let right = self.parse_call_expression()?;
                let span = combine_spans(expr.span(), right.span());
                expr = Expression::Binary(BinaryExpression {
                    left: Box::new(expr),
                    operator: BinaryOperator::Plus,
                    right: Box::new(right),
                    span,
                });
                continue;
            }
            break;
        }
        Ok(expr)
    }

    fn parse_comparison_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_addition_expression()?;
        loop {
            match self.peek() {
                Some((PaperToken::Geq, _)) => {
                    self.advance();
                    let right = self.parse_addition_expression()?;
                    let span = combine_spans(expr.span(), right.span());
                    expr = Expression::Binary(BinaryExpression {
                        left: Box::new(expr),
                        operator: BinaryOperator::Geq,
                        right: Box::new(right),
                        span,
                    });
                    continue;
                }
                Some((PaperToken::Lt, _)) => {
                    self.advance();
                    let right = self.parse_addition_expression()?;
                    let span = combine_spans(expr.span(), right.span());
                    expr = Expression::Binary(BinaryExpression {
                        left: Box::new(expr),
                        operator: BinaryOperator::Lt,
                        right: Box::new(right),
                        span,
                    });
                    continue;
                }
                Some((PaperToken::Gt, _)) => {
                    self.advance();
                    let right = self.parse_addition_expression()?;
                    let span = combine_spans(expr.span(), right.span());
                    expr = Expression::Binary(BinaryExpression {
                        left: Box::new(expr),
                        operator: BinaryOperator::Gt,
                        right: Box::new(right),
                        span,
                    });
                    continue;
                }
                _ => (),
            }
            break;
        }
        Ok(expr)
    }

    fn parse_call_expression(&mut self) -> miette::Result<Expression, ParserError> {
        // Parse the primary expression first. This will correctly parse the "log" identifier.
        let mut expr = self.parse_primary_expression()?;

        loop {
            // After parsing a primary expression, check for a left parenthesis.
            // If one is found, it's a function call.
            if self
                .peek()
                .map_or(false, |(t, _)| *t == PaperToken::LeftParenthesis)
            {
                expr = self.finish_call_expression(expr)?;
            } else {
                // If no parenthesis, it's just the primary expression.
                break;
            }
        }
        Ok(expr)
    }

    fn finish_call_expression(
        &mut self,
        callee: Expression,
    ) -> miette::Result<Expression, ParserError> {
        self.expect(PaperToken::LeftParenthesis)?;
        let mut args = Vec::new();

        // Check if the call has arguments
        if !self
            .peek()
            .map_or(false, |(t, _)| *t == PaperToken::RightParenthesis)
        {
            loop {
                args.push(self.parse_expression()?);
                // Check for a comma to see if there are more arguments
                if !self.peek().map_or(false, |(t, _)| *t == PaperToken::Comma) {
                    break;
                }
                self.expect(PaperToken::Comma)?;
            }
        }

        let (_, end_span) = self.expect(PaperToken::RightParenthesis)?;
        let span = combine_spans(callee.span(), end_span);

        Ok(Expression::FunctionCall(FunctionCallExpression {
            callee: Box::new(callee),
            arguments: args,
            span,
        }))
    }

    fn parse_primary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let span_before_advance = self.current_span();
        let cur = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance,
            })?;

        let tok = cur.0.clone();
        let span = cur.1;
        match tok {
            PaperToken::Number(n) => {
                Ok(Expression::NumberLiteral(NumberLiteral { value: n, span }))
            }
            PaperToken::Ident(s) => Ok(Expression::Identifier(Identifier { name: s, span })),
            PaperToken::String(s) => {
                Ok(Expression::StringLiteral(StringLiteral { value: s, span }))
            }
            // This case handles grouped expressions like `(1 + 2)`
            PaperToken::LeftParenthesis => {
                let expr = self.parse_expression()?;
                let (_, end_span) = self.expect(PaperToken::RightParenthesis)?;
                Ok(Expression::Grouped(GroupedExpression {
                    expression: Box::new(expr),
                    span: combine_spans(span, end_span),
                }))
            }
            _ => Err(ParserError::UnexpectedToken {
                found: tok,
                expected: None,
                expected_msg:
                    "Expected a number, identifier, string literal, or grouped expression."
                        .to_string(),
                span,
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

    fn current_span(&self) -> SourceSpan {
        if self.tokens.is_empty() {
            SourceSpan::from((0, 0))
        } else if self.is_at_end() {
            self.tokens.last().unwrap().1
        } else {
            self.tokens[self.current].1
        }
    }
}

fn combine_spans(span1: SourceSpan, span2: SourceSpan) -> SourceSpan {
    let start = span1.offset();
    let end = span2.offset() + span2.len();
    SourceSpan::from((start, end - start))
}
