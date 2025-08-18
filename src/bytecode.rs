use derive_more::Display;
use miette::SourceSpan;
use num_derive::{FromPrimitive, ToPrimitive};

#[derive(Debug, Clone, Copy, FromPrimitive, ToPrimitive, Display)]
#[repr(u8)]
pub enum Opcode {
    Constant,
    Constant16,
    GetEnumTag,      
    GetEnumPayload,  
    Leq,
    Dup,
    Add,
    Subtract,
    Not,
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
    BuildEnum,
    BuildVector,
    NewInstance,
    GetField,
    SetField,
}

// And this is the struct we let rustc optimize.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnumInstance {
    // A simple, small integer to identify which variant this is.
    // e.g., for `ares`, 0=ok, 1=e.
    pub tag: u8,

    // The data carried by the variant.
    // Since `Value` is `Copy`, this is very efficient.
    // For variants with no data (like a future `Option::None`),
    // we would just store `Value::Null`.
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub arity: usize,
    pub chunk: Chunk,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Display)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Object(usize),
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "<null>",
            Self::Bool(_) => "bool",
            Self::Num(_) => "num",
            Self::Object(_) => "obj",
        }
    }
    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub code: Vec<u8>,
    pub constants: Vec<Value>,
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

    pub fn add_constant(&mut self, value: Value) -> usize {
        self.constants.push(value);
        self.constants.len() - 1
    }

    pub fn write_u16(&mut self, value: u16, span: SourceSpan) {
        self.write_byte((value >> 8) as u8, span);
        self.write_byte(value as u8, span);
    }
}
