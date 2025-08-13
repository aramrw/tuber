use miette::SourceSpan;

#[derive(Debug, PartialEq, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LoopStatement {
    pub body: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ReturnStatement {
    pub value: Option<Expression>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LetStatement {
    pub name: Identifier,
    pub value: Expression,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct AssignmentStatement {
    pub name: Identifier,
    pub operator: AssignmentOperator,
    pub value: Expression,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum AssignmentOperator {
    Assign,     // =
    PlusAssign, // +=
}

#[derive(Debug, PartialEq, Clone)]
pub struct IfStatement {
    pub condition: Expression,
    pub then_branch: Vec<Statement>,
    pub else_branch: Option<Vec<Statement>>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LogStatement {
    pub expression: Expression,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Statement {
    Let(LetStatement),
    Expression(Expression),
    Loop(LoopStatement),
    Return(ReturnStatement),
    Assignment(AssignmentStatement),
    If(IfStatement),
    Log(LogStatement),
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

#[derive(Debug, PartialEq, Clone)]
pub struct StringLiteral {
    pub value: String,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct FunctionCallExpression {
    pub callee: Box<Expression>,
    pub arguments: Vec<Expression>,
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
    Geq
}

#[derive(Debug, PartialEq, Clone)]
pub enum Expression {
    Binary(BinaryExpression),
    Identifier(Identifier),
    NumberLiteral(NumberLiteral),
    StringLiteral(StringLiteral),
    FunctionCall(FunctionCallExpression),
}

impl Expression {
    pub fn span(&self) -> SourceSpan {
        match self {
            Expression::Binary(b) => b.span,
            Expression::Identifier(id) => id.span,
            Expression::NumberLiteral(n) => n.span,
            Expression::StringLiteral(s) => s.span,
            Expression::FunctionCall(fc) => fc.span,
        }
    }
}

