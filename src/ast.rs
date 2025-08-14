use miette::SourceSpan;

#[derive(Debug, PartialEq, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct FunctionDeclarationStatement {
    pub name: Identifier,
    pub parameters: Vec<Identifier>,
    pub body: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LoopStatement {
    pub body: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct BooleanLiteral {
    pub value: bool,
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
    pub mutable: bool,
}

#[derive(Debug, PartialEq, Clone)]
pub struct WhileStatement {
    pub condition: Expression,
    pub body: Vec<Statement>,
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
pub struct BreakStatement {
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct BlockStatement {
    pub statements: Vec<Statement>,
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
    Break(BreakStatement),
    While(WhileStatement),
    Block(BlockStatement),
    Function(FunctionDeclarationStatement),
}

impl Statement {
    pub fn span(&self) -> SourceSpan {
        match self {
            Statement::Let(s) => s.span,
            Statement::Expression(e) => e.span(),
            Statement::Loop(s) => s.span,
            Statement::Return(s) => s.span,
            Statement::Assignment(s) => s.span,
            Statement::If(s) => s.span,
            Statement::Break(s) => s.span,
            Statement::While(s) => s.span,
            Statement::Block(s) => s.span,
            Statement::Function(s) => s.span,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct Identifier {
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct NumberLiteral {
    pub value: f64,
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
    Geq,
}

#[derive(Debug, PartialEq, Clone)]
pub struct GroupedExpression {
    pub expression: Box<Expression>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryOperator {
    Not,
    Negate,
}

#[derive(Debug, PartialEq, Clone)]
pub struct UnaryExpression {
    pub operator: UnaryOperator,
    /// The expression to the right of the operator
    pub right: Box<Expression>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct IndexExpression {
    pub callee: Box<Expression>,
    pub index: Box<Expression>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Expression {
    Binary(BinaryExpression),
    Identifier(Identifier),
    NumberLiteral(NumberLiteral),
    StringLiteral(StringLiteral),
    FunctionCall(FunctionCallExpression),
    Grouped(GroupedExpression),
    BooleanLiteral(BooleanLiteral),
    Unary(UnaryExpression),
    Index(IndexExpression),
}

impl Expression {
    pub fn span(&self) -> SourceSpan {
        match self {
            Expression::Binary(b) => b.span,
            Expression::Identifier(id) => id.span,
            Expression::NumberLiteral(n) => n.span,
            Expression::StringLiteral(s) => s.span,
            Expression::FunctionCall(fc) => fc.span,
            Expression::Grouped(g) => g.span,
            Expression::BooleanLiteral(b) => b.span,
            Expression::Unary(u) => u.span,
            Expression::Index(i) => i.span,
        }
    }
}
