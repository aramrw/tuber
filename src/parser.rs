use logos::Logos;
use miette::{NamedSource, SourceSpan};

use crate::SOURCE_CONTEXT;
use crate::ast::{
    self, AssignmentOperator, AssignmentStatement, BinaryExpression, BinaryOperator,
    BreakStatement, Expression, FunctionCallExpression, GroupedExpression, Identifier, IfStatement,
    IndexExpression, LetStatement, LoopStatement, NumberLiteral, Program, ReturnStatement,
    Statement, StringLiteral, Type, WhileStatement,
};

fn unescape_string(s: &str) -> String {
    let mut unescaped = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => unescaped.push('\n'),
                Some('t') => unescaped.push('\t'),
                Some('r') => unescaped.push('\r'),
                Some('\\') => unescaped.push('\\'),
                Some('"') => unescaped.push('"'),
                Some(other) => {
                    unescaped.push('\\');
                    unescaped.push(other);
                }
                None => unescaped.push('\\'),
            }
        } else {
            unescaped.push(c);
        }
    }
    unescaped
}

#[derive(Logos, Debug, PartialEq, Clone)]
#[logos(skip(r"//[^\n]*|[ \t]+"))]
pub enum LanguageToken {
    #[token("\n")]
    Newline,

    Indent,
    Dedent,

    #[token("obj")]
    Obj,

    #[token("::")]
    DoubleColon,

    #[token("[")]
    LeftBracket,

    #[token("]")]
    RightBracket,

    #[token("fn")]
    Fn,

    #[token("let")]
    Let,

    #[token("mut")]
    Mut,

    /// ":"
    #[token(":")]
    Colon,

    #[token("|")]
    VerticalBar,

    #[token("==")]
    EqEq,
    #[token("!=")]
    BangEq,
    #[token("+=")]
    PlusAssign,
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

    #[token("while")]
    While,

    #[regex(r#""([^"]*)""#, |lex| {
        let content = &lex.slice()[1..lex.slice().len() - 1];
        unescape_string(content)
    })]
    String(String),

    #[regex(r"[0-9]+(\.[0-9]+)?", |lex| lex.slice().parse().ok())]
    Number(f64),

    #[regex("[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string())]
    Ident(String),

    #[token("break")]
    Break,

    #[token("true")]
    True,

    #[token("false")]
    False,

    #[token("!")]
    Bang,
}

#[derive(thiserror::Error, Debug, miette::Diagnostic)]
#[error("Parsing error")]
#[diagnostic(code(paper::parser::error))]
pub enum ParserError {
    #[error("Indentation error: {message}")]
    #[diagnostic(help("{help_message}"))]
    IndentationError {
        message: String,
        help_message: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Problematic indentation here")]
        span: SourceSpan,
    },

    #[error("Unexpected token: {found:?}")]
    /* The parser encountered a token it didn't expect. */
    #[diagnostic(help("{expected_msg}"))]
    UnexpectedToken {
        found: LanguageToken,
        expected: Option<LanguageToken>,
        expected_msg: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Unexpected token here")]
        span: SourceSpan,
    },

    #[error("Expected an identifier, but found {found:?}")]
    #[diagnostic(help("Expected an identifier after 'let'. For example: 'let myVar = 10;'"))]
    ExpectedIdentifier {
        found: LanguageToken,
        #[source_code]
        src: NamedSource<String>,
        #[label("Expected identifier here")]
        span: SourceSpan,
    },

    #[error("Expected a semicolon, but found {found:?}")]
    #[diagnostic(help("Statements must be terminated with a semicolon."))]
    ExpectedSemicolon {
        found: LanguageToken,
        #[source_code]
        src: NamedSource<String>,
        #[label("Expected semicolon here")]
        span: SourceSpan,
    },

    #[error("Unexpected end of input.")]
    #[diagnostic(help("The file ended unexpectedly."))]
    UnexpectedEndOfInput {
        #[source_code]
        src: NamedSource<String>,
        #[label("Unexpected end of input here")]
        span: SourceSpan,
    },
}

// Helper to create NamedSource from the global context
fn create_named_source() -> NamedSource<String> {
    let context = SOURCE_CONTEXT.read();
    if let Some(ctx) = context.as_ref() {
        NamedSource::new(&ctx.file_name, ctx.source.clone())
    } else {
        // Fallback in case context is not set
        NamedSource::new("unknown", "".to_string())
    }
}

pub struct Parser<'a> {
    tokens: &'a [(LanguageToken, SourceSpan)],
    current: usize,
}

impl<'a> Parser<'a> {
    fn parse_unary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Bang)
        {
            // We've confirmed the token is '!', so it's safe to unwrap.
            let (_, op_span) = self.advance().unwrap();
            let op_span = *op_span; // Copy the span value to drop the borrow.

            // Recursively call to handle multiple `!`'s, e.g., `!!variable`
            let right = self.parse_unary_expression()?;
            let span = combine_spans(op_span, right.span());

            return Ok(Expression::Unary(ast::UnaryExpression {
                operator: ast::UnaryOperator::Not,
                right: Box::new(right),
                span,
            }));
        }

        // If there's no unary operator, move on to higher-precedence expressions
        self.parse_left_expression()
    }

    fn parse_while_statement(&mut self) -> miette::Result<Statement, ParserError> {
        let (_, while_span) = self.expect(LanguageToken::While)?;
        let condition = self.parse_expression()?;
        self.expect(LanguageToken::Colon)?;

        let body = if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Indent)
        {
            // Multi-line block
            self.expect(LanguageToken::Indent)?;
            let mut statements = Vec::new();
            while !self
                .peek()
                .map_or(true, |(t, _)| *t == LanguageToken::Dedent)
            {
                statements.push(self.parse_statement()?);
            }
            let (_, _dedent_span) = self.expect(LanguageToken::Dedent)?;
            statements
        } else if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Newline)
        {
            // If there's a newline but no indent, it's an indentation error
            let (_, span) = self.expect(LanguageToken::Newline)?; // Consume the newline
            return Err(ParserError::IndentationError {
                message: "Expected an indented block after 'while' condition.".to_string(),
                help_message: "Blocks of code (like while loops) must be indented.".to_string(),
                src: create_named_source(),
                span,
            });
        } else {
            // If it's not an indent and not a newline, it's a single-line statement
            vec![self.parse_statement()?]
        };

        let end_span = body.last().map_or(while_span, |s| s.span());

        Ok(Statement::While(WhileStatement {
            condition,
            body,
            span: combine_spans(while_span, end_span),
        }))
    }

    pub fn new(tokens: &'a [(LanguageToken, SourceSpan)]) -> Self {
        Self { tokens, current: 0 }
    }

    pub fn parse_program(&mut self) -> miette::Result<Program, ParserError> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            // e// println! ("Parser: parse_program loop. Peeking: {peek_token:?}", peek_token = self.peek());
            statements.push(self.parse_statement()?);
            // e// println! ("Parser: parse_program loop. After statement. Current token: {current_token:?}", current_token = self.tokens.get(self.current));
        }
        Ok(Program { statements })
    }

    fn parse_break_statement(&mut self) -> miette::Result<BreakStatement, ParserError> {
        let (_, start_span) = self.expect(LanguageToken::Break)?;
        let (_, end_span) = self.expect(LanguageToken::Semicolon)?;

        Ok(BreakStatement {
            span: combine_spans(start_span, end_span),
        })
    }

    fn parse_statement(&mut self) -> miette::Result<Statement, ParserError> {
        match self.peek() {
            Some((LanguageToken::Indent, _)) => {
                let (_, token_span) = self.expect(LanguageToken::Indent)?;

                let source_context_guard = SOURCE_CONTEXT.read();
                let source_str = &source_context_guard.as_ref().unwrap().source; // Access the source string directly

                // Calculate the line start offset
                let line_start_offset = source_str[..token_span.offset()]
                    .rfind('\n')
                    .map_or(0, |i| i + 1);

                // Calculate the length of leading whitespace
                let line_content = &source_str[line_start_offset..]; // From line start to end of source
                let leading_whitespace_len = line_content
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .count();

                // Create the correct span
                let correct_span = SourceSpan::from((line_start_offset, leading_whitespace_len));

                return Err(ParserError::IndentationError {
                    message: "Too much indentation.".to_string(),
                    help_message: "This line is over-indented. Remove some indentation."
                        .to_string(),
                    src: create_named_source(), // Still need to pass NamedSource
                    span: correct_span,
                });
            }
            Some((LanguageToken::Lt, _)) => {
                // A function starting with `<type>` (has a return type)
                Ok(Statement::Function(self.parse_function_statement()?))
            }
            Some((LanguageToken::Fn, _)) => {
                Ok(Statement::Function(self.parse_function_statement()?))
            }
            Some((LanguageToken::Return, _)) => {
                Ok(Statement::Return(self.parse_return_statement()?))
            }
            Some((LanguageToken::Break, _)) => Ok(Statement::Break(self.parse_break_statement()?)),
            Some((LanguageToken::Let, _)) => Ok(Statement::Let(self.parse_let_statement()?)),
            Some((LanguageToken::If, _)) => Ok(Statement::If(self.parse_if_statement()?)),
            Some((LanguageToken::While, _)) => self.parse_while_statement(),
            Some((LanguageToken::Loop, _)) => Ok(Statement::Loop(self.parse_loop_statement()?)),
            Some((LanguageToken::Ident(_), _)) => {
                if let Some((next_tok, _)) = self.tokens.get(self.current + 1) {
                    if *next_tok == LanguageToken::Assign || *next_tok == LanguageToken::PlusAssign
                    {
                        let (ident_tok, ident_span) = self.advance().cloned().unwrap();
                        let name = match ident_tok {
                            LanguageToken::Ident(s) => s.clone(),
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
                self.expect(LanguageToken::Semicolon)?;
                Ok(Statement::Expression(expr))
            }
            _ => {
                let expr = self.parse_expression()?;
                self.expect(LanguageToken::Semicolon)?;
                Ok(Statement::Expression(expr))
            }
        }
    }

    // This function handles everything *before* the `fn` keyword. It loops to
    // allow for multiple prefixes, like `<self> <user>`.
    fn parse_function_prefixes(
        &mut self,
    ) -> miette::Result<(ast::FunctionKind, Option<ast::Type>, Option<SourceSpan>), ParserError>
    {
        let mut kind = ast::FunctionKind::Normal;
        let mut return_type = None;
        let mut start_span: Option<SourceSpan> = None;

        loop {
            if self.peek().map_or(false, |(t, _)| *t == LanguageToken::Lt) {
                if start_span.is_none() {
                    start_span = Some(self.peek().unwrap().1);
                }

                // Look ahead to see if this is `<self>` or a type annotation.
                if let Some((LanguageToken::Ident(s), _)) = self.tokens.get(self.current + 1) {
                    if s == "self" {
                        // It's a method prefix.
                        self.advance(); // consume '<'
                        self.advance(); // consume 'self'
                        self.expect(LanguageToken::Gt)?; // consume '>'
                        kind = ast::FunctionKind::Method;
                        continue; // Loop again for a possible return type.
                    }
                }

                // If it wasn't `<self>`, it must be a return type prefix.
                self.advance(); // consume '<'
                let (type_name_tok, type_name_span) = self.expect_identifier()?;
                let type_ident = Identifier {
                    name: match type_name_tok {
                        LanguageToken::Ident(s) => s,
                        _ => unreachable!(),
                    },
                    span: type_name_span,
                };
                self.expect(LanguageToken::Gt)?; // consume '>'
                return_type = Some(ast::Type::Identifier(type_ident));
            } else {
                // No more prefixes found.
                break;
            }
        }

        Ok((kind, return_type, start_span))
    }

    // This function handles everything after the function signature's `:`. It correctly
    // parses both single-line statements and indented blocks.
    fn parse_function_body(&mut self) -> miette::Result<Vec<ast::Statement>, ParserError> {
        self.expect(LanguageToken::Colon)?;

        if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Indent)
        {
            // Multi-line block
            self.expect(LanguageToken::Indent)?;
            let mut statements = Vec::new();
            while !self
                .peek()
                .map_or(true, |(t, _)| *t == LanguageToken::Dedent)
            {
                statements.push(self.parse_statement()?);
            }
            self.expect(LanguageToken::Dedent)?;
            Ok(statements)
        } else {
            // Single-line statement
            Ok(vec![self.parse_statement()?])
        }
    }

    // This function handles the `(...)` part of a function signature, including
    // parsing the name and type for each parameter.
    fn parse_function_parameters(&mut self) -> miette::Result<Vec<ast::Parameter>, ParserError> {
        self.expect(LanguageToken::LeftParenthesis)?;
        let mut parameters = Vec::new();

        if !self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::RightParenthesis)
        {
            loop {
                let (param_tok, param_span) = self.expect_identifier()?;
                let param_name = Identifier {
                    name: match param_tok {
                        LanguageToken::Ident(s) => s,
                        _ => unreachable!(),
                    },
                    span: param_span,
                };

                // Each parameter must have a type annotation (e.g., `: number`).
                let type_annotation = self.parse_type_annotation()?;

                parameters.push(ast::Parameter {
                    name: param_name,
                    type_annotation,
                    span: combine_spans(param_span, self.current_span()), // Approximate span
                });

                if !self
                    .peek()
                    .map_or(false, |(t, _)| *t == LanguageToken::Comma)
                {
                    break;
                }
                self.expect(LanguageToken::Comma)?;
            }
        }

        self.expect(LanguageToken::RightParenthesis)?;
        Ok(parameters)
    }

    // --- The Conductor ---
    // This is the main entry point for parsing a function. Its only job is to
    // call the specialized worker functions in the correct order and assemble
    // the final AST node.
    fn parse_function_statement(
        &mut self,
    ) -> miette::Result<ast::FunctionDeclarationStatement, ParserError> {
        // 1. Parse all optional prefixes (<self>, <type>) that come before "fn".
        let (kind, return_type, prefix_span) = self.parse_function_prefixes()?;

        // 2. Parse the mandatory core signature: "fn", name, and parameters.
        let (_, fn_span) = self.expect(LanguageToken::Fn)?;
        let (name_tok, name_span) = self.expect_identifier()?;
        let name = Identifier {
            name: match name_tok {
                LanguageToken::Ident(s) => s,
                _ => unreachable!(),
            },
            span: name_span,
        };
        let parameters = self.parse_function_parameters()?;

        // 3. Parse the function body.
        let body = self.parse_function_body()?;

        // 4. Assemble the final AST node and calculate its total span.
        let start_span = prefix_span.unwrap_or(fn_span);
        let end_span = body.last().map_or(start_span, |s| s.span());

        Ok(ast::FunctionDeclarationStatement {
            kind,
            name,
            parameters,
            body,
            return_type,
            span: combine_spans(start_span, end_span),
        })
    }

    fn parse_return_statement(&mut self) -> miette::Result<ReturnStatement, ParserError> {
        let (_, start_span) = self.expect(LanguageToken::Return)?;
        let mut value = None;
        if !self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Semicolon)
        {
            value = Some(self.parse_expression()?);
        }
        let (_, end_span) = self.expect(LanguageToken::Semicolon)?;
        Ok(ReturnStatement {
            value,
            span: combine_spans(start_span, end_span),
        })
    }

    fn parse_loop_statement(&mut self) -> miette::Result<LoopStatement, ParserError> {
        let (_, loop_span) = self.expect(LanguageToken::Loop)?;
        self.expect(LanguageToken::Colon)?;

        let body = if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Indent)
        {
            // Multi-line block
            self.expect(LanguageToken::Indent)?;
            let mut statements = Vec::new();
            while !self
                .peek()
                .map_or(true, |(t, _)| *t == LanguageToken::Dedent)
            {
                statements.push(self.parse_statement()?);
            }
            let (_, _dedent_span) = self.expect(LanguageToken::Dedent)?;
            statements
        } else if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Newline)
        {
            // If there's a newline but no indent, it's an indentation error
            let (_, span) = self.expect(LanguageToken::Newline)?; // Consume the newline
            return Err(ParserError::IndentationError {
                message: "Expected an indented block after 'loop' declaration.".to_string(),
                help_message: "Blocks of code (like loop bodies) must be indented.".to_string(),
                src: create_named_source(),
                span,
            });
        } else {
            // If it's not an indent and not a newline, it's a single-line statement
            vec![self.parse_statement()?]
        };

        let end_span = body.last().map_or(loop_span, |s| s.span());

        Ok(LoopStatement {
            body,
            span: combine_spans(loop_span, end_span),
        })
    }

    fn parse_let_statement(&mut self) -> miette::Result<LetStatement, ParserError> {
        let (_, let_span) = self.expect(LanguageToken::Let)?;

        let mutable = if self.peek().map_or(false, |(t, _)| *t == LanguageToken::Mut) {
            self.advance(); // consume 'mut'
            true
        } else {
            false
        };

        let (name_tok, name_span) = self.expect_identifier()?;
        let name = match name_tok {
            LanguageToken::Ident(s) => s.clone(),
            _ => unreachable!(),
        };
        let ident = Identifier {
            name,
            span: name_span,
        };

        let type_annotation = match self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Colon)
        {
            true => Some(self.parse_type_annotation()?),
            false => None,
        };

        self.expect(LanguageToken::Assign)?;
        let value = self.parse_expression()?;

        let span_before_advance = self.current_span();
        let (semi_tok, semi_span) =
            self.advance()
                .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                    span: span_before_advance,
                    src: create_named_source(),
                })?;
        if *semi_tok != LanguageToken::Semicolon {
            return Err(ParserError::ExpectedSemicolon {
                found: semi_tok.clone(),
                span: *semi_span,
                src: create_named_source(),
            });
        }

        Ok(LetStatement {
            name: ident,
            value,
            span: combine_spans(let_span, *semi_span),
            mutable,
            type_annotation,
        })
    }

    /// consume an expect token or error
    pub fn expect(
        &mut self,
        expected: LanguageToken,
    ) -> miette::Result<(LanguageToken, SourceSpan), ParserError> {
        let span_before_advance = self.current_span();
        let next = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance,
                src: create_named_source(),
            })?;
        if next.0 == expected {
            Ok((next.0.clone(), next.1))
        } else {
            Err(ParserError::UnexpectedToken {
                found: next.0.clone(),
                expected: None,
                expected_msg: format!("Expected {:?}", expected),
                span: next.1,
                src: create_named_source(),
            })
        }
    }

    fn expect_identifier(&mut self) -> miette::Result<(LanguageToken, SourceSpan), ParserError> {
        let span_before_advance = self.current_span();
        let next = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance,
                src: create_named_source(),
            })?;
        match next.0 {
            LanguageToken::Ident(_) => Ok((next.0.clone(), next.1)),
            _ => Err(ParserError::ExpectedIdentifier {
                found: next.0.clone(),
                span: next.1,
                src: create_named_source(),
            }),
        }
    }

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
                src: create_named_source(),
            })?;
        let op = next.0.clone();
        let op_span = next.1;

        let operator = match op {
            LanguageToken::Assign => AssignmentOperator::Assign,
            LanguageToken::PlusAssign => AssignmentOperator::PlusAssign,
            _ => {
                return Err(ParserError::UnexpectedToken {
                    found: op.clone(),
                    expected: None,
                    expected_msg: "Expected assignment operator".to_string(),
                    span: op_span,
                    src: create_named_source(),
                });
            }
        };

        let value = self.parse_expression()?;

        let span_before_advance = self.current_span();
        let (semi_tok, semi_span) =
            self.advance()
                .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                    span: span_before_advance,
                    src: create_named_source(),
                })?;
        if *semi_tok != LanguageToken::Semicolon {
            return Err(ParserError::ExpectedSemicolon {
                found: semi_tok.clone(),
                span: *semi_span,
                src: create_named_source(),
            });
        }

        Ok(AssignmentStatement {
            name: name.clone(),
            operator,
            value,
            span: combine_spans(name.span, *semi_span),
        })
    }

    fn parse_if_statement(&mut self) -> miette::Result<IfStatement, ParserError> {
        let (_, if_span) = self.expect(LanguageToken::If)?;
        let condition = self.parse_expression()?;
        self.expect(LanguageToken::Colon)?;

        let then_branch = if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Indent)
        {
            // Multi-line block
            self.expect(LanguageToken::Indent)?;
            let mut statements = Vec::new();
            while !self
                .peek()
                .map_or(true, |(t, _)| *t == LanguageToken::Dedent)
            {
                statements.push(self.parse_statement()?);
            }
            let (_, _dedent_span) = self.expect(LanguageToken::Dedent)?;
            statements
        } else if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Newline)
        {
            // If there's a newline but no indent, it's an indentation error
            let (_, span) = self.expect(LanguageToken::Newline)?; // Consume the newline
            return Err(ParserError::IndentationError {
                message: "Expected an indented block after 'if' condition.".to_string(),
                help_message: "Blocks of code (like if statements) must be indented.".to_string(),
                src: create_named_source(),
                span,
            });
        } else {
            // Single-line statement
            vec![self.parse_statement()?]
        };

        let mut end_span = then_branch.last().unwrap().span();
        let else_branch = if self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::Else)
        {
            self.advance(); // consume 'else'
            self.expect(LanguageToken::Colon)?;

            let else_statements = if self
                .peek()
                .map_or(false, |(t, _)| *t == LanguageToken::Indent)
            {
                // Multi-line else block
                self.expect(LanguageToken::Indent)?;
                let mut statements = Vec::new();
                while !self
                    .peek()
                    .map_or(true, |(t, _)| *t == LanguageToken::Dedent)
                {
                    statements.push(self.parse_statement()?);
                }
                let (_, _dedent_span) = self.expect(LanguageToken::Dedent)?;
                statements
            } else if self
                .peek()
                .map_or(false, |(t, _)| *t == LanguageToken::Newline)
            {
                // If there's a newline but no indent, it's an indentation error
                let (_, span) = self.expect(LanguageToken::Newline)?; // Consume the newline
                return Err(ParserError::IndentationError {
                    message: "Expected an indented block after 'else' keyword.".to_string(),
                    help_message: "Blocks of code (like else statements) must be indented."
                        .to_string(),
                    src: create_named_source(),
                    span,
                });
            } else {
                // Single-line else
                vec![self.parse_statement()?]
            };
            end_span = else_statements.last().unwrap().span();
            Some(else_statements)
        } else {
            None
        };

        Ok(IfStatement {
            condition,
            then_branch,
            else_branch,
            span: combine_spans(if_span, end_span),
        })
    }

    pub fn parse_expression(&mut self) -> miette::Result<Expression, ParserError> {
        self.parse_equality_expression()
    }

    fn parse_equality_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let mut expr = self.parse_comparison_expression()?;
        loop {
            if let Some((LanguageToken::EqEq, _)) = self.peek() {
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
            } else if let Some((LanguageToken::BangEq, _)) = self.peek() {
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
        let mut expr = self.parse_unary_expression()?; // <-- Changed from parse_left_expression
        loop {
            if let Some((LanguageToken::Plus, _)) = self.peek() {
                self.advance();
                let right = self.parse_unary_expression()?; // <-- Changed from parse_left_expression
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
                Some((LanguageToken::Geq, _)) => {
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
                Some((LanguageToken::Lt, _)) => {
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
                Some((LanguageToken::Gt, _)) => {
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
        let mut expr = self.parse_primary_expression()?;

        loop {
            if self
                .peek()
                .map_or(false, |(t, _)| *t == LanguageToken::LeftParenthesis)
            {
                expr = self.finish_call_expression(expr)?;
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn finish_call_expression(
        &mut self,
        callee: Expression,
    ) -> miette::Result<Expression, ParserError> {
        self.expect(LanguageToken::LeftParenthesis)?;
        let mut args = Vec::new();

        if !self
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::RightParenthesis)
        {
            loop {
                args.push(self.parse_expression()?);
                if !self
                    .peek()
                    .map_or(false, |(t, _)| *t == LanguageToken::Comma)
                {
                    break;
                }
                self.expect(LanguageToken::Comma)?;
            }
        }

        let (_, end_span) = self.expect(LanguageToken::RightParenthesis)?;
        let span = combine_spans(callee.span(), end_span);

        Ok(Expression::FunctionCall(FunctionCallExpression {
            callee: Box::new(callee),
            arguments: args,
            span,
        }))
    }

    fn parse_type_annotation(&mut self) -> miette::Result<Type, ParserError> {
        self.expect(LanguageToken::Colon)?;
        let (name_tok, name_span) = self.expect_identifier()?;
        let type_name = match name_tok {
            LanguageToken::Ident(s) => s,
            _ => unreachable!(),
        };
        let identifier = Identifier {
            name: type_name,
            span: name_span,
        };
        Ok(Type::Identifier(identifier))
    }

    fn parse_primary_expression(&mut self) -> miette::Result<Expression, ParserError> {
        let span_before_advance = self.current_span();
        let cur = self
            .advance()
            .ok_or_else(|| ParserError::UnexpectedEndOfInput {
                span: span_before_advance,
                src: create_named_source(),
            })?;

        let tok = cur.0.clone();
        let span = cur.1;
        match tok {
            LanguageToken::Number(n) => {
                Ok(Expression::NumberLiteral(NumberLiteral { value: n, span }))
            }
            LanguageToken::Ident(s) => Ok(Expression::Identifier(Identifier { name: s, span })),
            LanguageToken::String(s) => {
                Ok(Expression::StringLiteral(StringLiteral { value: s, span }))
            }
            LanguageToken::True => Ok(Expression::BoolLiteral(ast::BoolLiteral {
                value: true,
                span,
            })),
            LanguageToken::False => Ok(Expression::BoolLiteral(ast::BoolLiteral {
                value: false,
                span,
            })),
            LanguageToken::LeftBracket => {
                // We have to "put back" the token we just consumed
                // because the helper function expects to consume it.
                // A slightly better design would have this function peek first.
                self.current -= 1;
                ast::VectorLiteral::parse(self)
            }
            LanguageToken::LeftParenthesis => {
                let expr = self.parse_expression()?;
                let (_, end_span) = self.expect(LanguageToken::RightParenthesis)?;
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
                src: create_named_source(),
            }),
        }
    }

    fn finish_index_expression(
        &mut self,
        callee: Expression,
    ) -> miette::Result<Expression, ParserError> {
        self.expect(LanguageToken::LeftBracket)?;
        let index = self.parse_expression()?;
        let (_, end_span) = self.expect(LanguageToken::RightBracket)?;
        Ok(Expression::Index(IndexExpression {
            callee: Box::new(callee.clone()),
            index: Box::new(index),
            span: combine_spans(callee.span(), end_span),
        }))
    }

    // This function is only called when we've already seen an expression
    // and the *next* token is '::'.
    fn finish_path_expression(
        &mut self,
        callee: Expression,
    ) -> miette::Result<Expression, ParserError> {
        // The expression on the left of '::' MUST be a simple identifier.
        // For example, `(1+2)::member` is invalid.
        let base = match callee {
            Expression::Identifier(id) => id,
            _ => {
                // We can create a more specific error for this later.
                // For now, we can say we found an unexpected token where the '::' is.
                return Err(ParserError::UnexpectedToken {
                    found: LanguageToken::DoubleColon, // The token that triggered this error
                    expected: None,
                    expected_msg:
                        "Expected a field or method call, not '::' after this expression."
                            .to_string(),
                    span: self.peek().unwrap().1, // The span of the '::'
                    src: create_named_source(),
                });
            }
        };

        // We know the next token is '::', so consume it.
        self.expect(LanguageToken::DoubleColon)?;

        // Parse the identifier on the right side of the '::'.
        let (member_tok, member_span) = self.expect_identifier()?;
        let member_name = match member_tok {
            LanguageToken::Ident(s) => s,
            _ => unreachable!(), // expect_identifier guarantees this.
        };
        let member = Identifier {
            name: member_name,
            span: member_span,
        };

        // Combine the spans for accurate error reporting later.
        let final_span = combine_spans(base.span, member.span);

        // Construct and return the new, more complex PathExpression.
        Ok(Expression::Path(ast::PathExpression {
            base,
            member,
            span: final_span,
        }))
    }

    fn parse_left_expression(&mut self) -> miette::Result<Expression, ParserError> {
        // 1. Get the initial part of the expression (a variable, a number, etc.)
        let mut expr = self.parse_primary_expression()?;

        // 2. Loop to see if we need to build on top of it.
        loop {
            // Peek at the next token without consuming it.
            if let Some((next_token, _)) = self.peek() {
                match next_token {
                    LanguageToken::LeftParenthesis => {
                        // It's a function call. Let the worker handle it.
                        expr = self.finish_call_expression(expr)?;
                    }
                    LanguageToken::LeftBracket => {
                        // It's an index operation.
                        expr = self.finish_index_expression(expr)?;
                    }
                    LanguageToken::DoubleColon => {
                        // It's a path. Our new worker will take over.
                        expr = self.finish_path_expression(expr)?;
                    }
                    // If it's none of the above, this expression is complete.
                    _ => break,
                }
            } else {
                // End of tokens.
                break;
            }
        }

        Ok(expr)
    }

    pub fn peek(&self) -> Option<&(LanguageToken, SourceSpan)> {
        self.tokens.get(self.current)
    }

    fn advance(&mut self) -> Option<&(LanguageToken, SourceSpan)> {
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

pub fn combine_spans(span1: SourceSpan, span2: SourceSpan) -> SourceSpan {
    let start = span1.offset();
    let end = span2.offset() + span2.len();
    SourceSpan::from((start, end - start))
}
