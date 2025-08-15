use derive_more::Display;
use miette::SourceSpan;
use num_derive::{FromPrimitive, ToPrimitive};

#[derive(Debug, Clone, Copy, FromPrimitive, ToPrimitive, Display)]
#[repr(u8)]
pub enum Opcode {
    Constant,
    Constant16,
    Add,
    Not,
    Subtract,
    Multiply,
    Divide,
    Negate,
    Return,
    DefineGlobal,
    SetGlobal,
    GetGlobal,
    Log,
    DefineGlobal16,
    GetGlobal16,
    SetGlobal16,
    Jump,
    JumpIfFalse,
    Equal,
    NotEqual,
    Less,
    Greater,
    Geq,
    Pop,
    GetLocal,
    SetLocal,
    GetLocal16,
    SetLocal16,
    Call,
    Index,
    TypeOf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub arity: usize,
    pub chunk: Chunk,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Display)]
pub enum PrimitiveValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    #[display("<fn {name}>", name = "_0.name")]
    Function(Box<Function>),
}

impl PrimitiveValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            PrimitiveValue::Null => "<null>",
            PrimitiveValue::Bool(_) => "bool",
            PrimitiveValue::Number(_) => "number",
            PrimitiveValue::String(_) => "string",
            PrimitiveValue::Function(_) => "fn",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub code: Vec<u8>,
    pub constants: Vec<PrimitiveValue>,
    pub spans: Vec<SourceSpan>,
}

impl Chunk {
    pub fn new() -> Self {
        Chunk {
            code: vec![],
            constants: vec![],
            spans: vec![],
        }
    }

    pub fn write_byte(&mut self, byte: u8, span: SourceSpan) {
        self.code.push(byte);
        self.spans.push(span);
    }

    pub fn add_constant(&mut self, value: PrimitiveValue) -> usize {
        self.constants.push(value);
        self.constants.len() - 1
    }

    pub fn write_u16(&mut self, value: u16, span: SourceSpan) {
        self.write_byte((value >> 8) as u8, span);
        self.write_byte(value as u8, span);
    }
}
