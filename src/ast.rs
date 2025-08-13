use miette::SourceSpan;

#[derive(Debug, PartialEq, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Statement {
    Let(LetStatement),
    Expression(Expression),
    Log(LogStatement),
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

#[derive(Debug, PartialEq, Clone)]
pub enum Expression {
    Binary(BinaryExpression),
    Identifier(Identifier),
    NumberLiteral(NumberLiteral),
    StringLiteral(StringLiteral),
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
