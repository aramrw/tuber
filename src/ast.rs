use miette::SourceSpan;

use crate::{
    Parser, ParserError,
    parser::{LanguageToken, combine_spans},
};

#[derive(Debug, PartialEq, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ImplStatement {
    pub name: Identifier, // the type being implemented (e.g., 'point')
    pub methods: Vec<FunctionDeclarationStatement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Expression {
    Binary(BinaryExpression),
    Identifier(Identifier),
    FloatLiteral(FloatLiteral),
    StringLiteral(StringLiteral),
    FunctionCall(FunctionCallExpression),
    Grouped(GroupedExpression),
    BoolLiteral(BoolLiteral),
    Unary(UnaryExpression),
    Index(IndexExpression),
    Vector(VectorLiteral),
    Path(PathExpression),
    New(NewExpression),
    MemberAccess(MemberAccessExpression),
    EnumShorthand(Identifier),
}

impl Expression {
    pub fn span(&self) -> SourceSpan {
        match self {
            Expression::Binary(b) => b.span,
            Expression::Identifier(id) => id.span,
            Expression::FloatLiteral(n) => n.span,
            Expression::StringLiteral(s) => s.span,
            Expression::FunctionCall(fc) => fc.span,
            Expression::Grouped(g) => g.span,
            Expression::BoolLiteral(b) => b.span,
            Expression::Unary(u) => u.span,
            Expression::Index(i) => i.span,
            Expression::Vector(a) => a.span,
            Expression::Path(p) => p.span,
            Expression::New(n) => n.span,
            Expression::MemberAccess(m) => m.span,
            Expression::EnumShorthand(id) => id.span,
        }
    }
}

// We need a new struct for parameters that include types
#[derive(Debug, PartialEq, Clone)]
pub struct Parameter {
    pub name: Identifier,
    pub type_annotation: Type,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LoopStatement {
    pub body: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum ObjectInitializer {
    // For positional arguments, e.g., `101`
    Positional(Expression),
    // For named arguments, e.g., `name: "Sword"`
    Named { name: Identifier, value: Expression },
}

#[derive(Debug, PartialEq, Clone)]
pub struct BoolLiteral {
    pub value: bool,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ReturnStatement {
    pub value: Option<Expression>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct FieldDeclaration {
    pub name: Identifier,
    pub type_annotation: Type,
}

#[derive(Debug, PartialEq, Clone)]
pub enum FunctionKind {
    Normal,
    Method,
    EntryPoint,
}

#[derive(Debug, PartialEq, Clone)]
pub struct FunctionDeclarationStatement {
    pub kind: FunctionKind,
    pub name: Identifier,
    pub parameters: Vec<Parameter>,
    pub body: Vec<Statement>,
    pub span: SourceSpan,
    pub return_type: Type,
}

#[derive(Debug, PartialEq, Clone)]
pub struct PathExpression {
    pub base: Identifier,
    pub member: Identifier,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ObjectDeclarationStatement {
    pub name: Identifier,
    pub fields: Vec<FieldDeclaration>,
    pub span: SourceSpan,
}

// NEW: For creating an instance, e.g., `point{}`
#[derive(Debug, PartialEq, Clone)]
pub struct NewExpression {
    pub name: Identifier,
    pub arguments: Vec<ObjectInitializer>,
    // We can add field initializers like `Point{x: 1}` later.
    // For now, it's always empty.
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct VariantDeclaration {
    pub name: Identifier,
    pub payload_type: Option<Type>, // e.g., the `string` in `Ok(string)`
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct EnumDeclarationStatement {
    pub name: Identifier,
    pub variants: Vec<VariantDeclaration>,
    pub span: SourceSpan,
}

// NEW: For accessing a field, e.g., `p.x`
#[derive(Debug, PartialEq, Clone)]
pub struct MemberAccessExpression {
    pub object: Box<Expression>, // The expression on the left of the dot (e.g., `p_mut`)
    pub member: Identifier,      // The field name on the right (e.g., `x`)
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct MemberAssignmentStatement {
    pub object: Box<Expression>,
    pub member: Identifier,
    pub value: Expression,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LetStatement {
    pub name: Identifier,
    pub value: Expression,
    pub span: SourceSpan,
    pub mutable: bool,
    pub type_annotation: Option<Type>,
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
pub enum MatchPatternKind {
    Variant {
        // Now optional, to handle shorthand `apple:`
        enum_name: Option<Identifier>,
        variant_name: Identifier,
        binding: Option<Identifier>,
    },
    // for the `_` pattern
    Wildcard,
}

#[derive(Debug, PartialEq, Clone)]
pub struct MatchPattern {
    pub kind: MatchPatternKind,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct MatchArm {
    pub pattern: MatchPattern,
    pub body: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub struct MatchStatement {
    pub expression: Expression,
    pub arms: Vec<MatchArm>,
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
    ObjectDeclaration(ObjectDeclarationStatement),
    MemberAssignment(MemberAssignmentStatement),
    EnumDeclaration(EnumDeclarationStatement),
    Match(MatchStatement),
    Impl(ImplStatement),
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
            Statement::ObjectDeclaration(s) => s.span,
            Statement::MemberAssignment(s) => s.span,
            Statement::EnumDeclaration(s) => s.span,
            Statement::Match(s) => s.span,
            Statement::Impl(s) => s.span,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct FloatLiteral {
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
    Subtract,
    Leq,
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
pub struct Identifier {
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Type {
    Identifier(Identifier),
}

#[derive(Debug, PartialEq, Clone)]
pub struct VectorLiteral {
    pub elements: Vec<Expression>,
    pub span: SourceSpan,
}
impl VectorLiteral {
    pub fn parse(p: &mut Parser) -> miette::Result<Expression, ParserError> {
        let (_, start_bracket) = p.expect(LanguageToken::LeftBracket)?;
        let mut elements = Vec::new();

        if !p
            .peek()
            .map_or(false, |(t, _)| *t == LanguageToken::RightBracket)
        {
            loop {
                elements.push(p.parse_expression()?);
                // if its not a comma break the loop
                if !p.peek().map_or(false, |(t, _)| *t == LanguageToken::Comma) {
                    break;
                }

                p.expect(LanguageToken::Comma)?;
            }
        }

        let (_, end_bracket) = p.expect(LanguageToken::RightBracket)?;
        let span = combine_spans(start_bracket, end_bracket);

        Ok(Expression::Vector(VectorLiteral { elements, span }))
    }
}
