use miette::SourceSpan;

#[derive(Debug, PartialEq, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LoopStatement {
    // The statement to be executed repeatedly.
    pub body: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ReturnStatement {
    // The value to return. optional.
    pub value: Option<Expression>,
    pub span: SourceSpan,
}

/// [Statement]s are (an action to be performed) rather than an [Expression] (something that evaluates to a value).
#[derive(Debug, PartialEq, Clone)]
pub enum Statement {
    Let(LetStatement),
    Expression(Expression),
    Loop(LoopStatement),
    Return(ReturnStatement),
}

#[derive(Debug, PartialEq, Clone)]
pub struct LogStatement {
    pub expression: Expression,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LetStatement {
    pub name: Identifier,
    pub value: Expression,
    pub span: SourceSpan,
}

// This is the new struct
#[derive(Debug, PartialEq, Clone)]
pub struct FunctionCallExpression {
    /// The expression being called. Often an Identifier, but could be another call.
    pub callee: Box<Expression>,
    /// The list of arguments passed to the call.
    pub arguments: Vec<Expression>,
    /// The source span for error reporting, from the callee to the closing ')'.
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Expression {
    Binary(BinaryExpression),
    Identifier(Identifier),
    NumberLiteral(NumberLiteral),
    StringLiteral(StringLiteral),
    FunctionCall(FunctionCallExpression),
}

#[derive(Debug, PartialEq, Clone)]
pub struct StringLiteral {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct BinaryExpression {
    pub left: Box<Expression>,
    pub operator: BinaryOperator,
    pub right: Box<Expression>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum BinaryOperator {
    Plus,
    EqEq,
    BangEq,
    Lt,
    Gt,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Identifier {
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct NumberLiteral {
    pub value: i64,
    pub span: SourceSpan,
}
