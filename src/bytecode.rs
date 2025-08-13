///! The bytcode for paper
///
///
/// Paper Opcode
use derive_more::Display;
use num_derive::{FromPrimitive, ToPrimitive};

#[derive(Debug, Clone, Copy, FromPrimitive, ToPrimitive, Display)]
#[repr(u8)]
pub enum Opcode {
    Constant,
    Constant16,
    Add,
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
}

/// A compiled function value used by the VM.
///
/// Contains the function's bytecode (`Chunk`), its `name`, and `arity` (the
/// number of parameters the function accepts).
///
#[derive(Debug, Clone)]
pub struct Function {
    /// Number of parameters this function takes.
    /// Used by the call dispatcher / frame setup to validate and read arguments.
    pub arity: usize,

    /// The bytecode, constants, and other metadata for the function.
    pub chunk: Chunk,

    /// Human-readable name for the function (useful in errors and debugging).
    /// Anonymous functions can use an empty string.
    pub name: String,
}

#[derive(Debug, Clone, Display)]
pub enum PrimitiveValue {
    #[display("<null>")]
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    #[display("<fn {}>", _0.name)]
    Function(Box<Function>),
}

#[derive(Debug, Clone)]
pub struct Chunk {
    pub code: Vec<u8>,
    pub constants: Vec<PrimitiveValue>,
}

impl Chunk {
    pub fn new() -> Self {
        Chunk {
            code: Vec::new(),
            constants: Vec::new(),
        }
    }

    pub fn write_byte(&mut self, byte: u8) {
        self.code.push(byte);
    }

    pub fn add_constant(&mut self, value: PrimitiveValue) -> usize {
        self.constants.push(value);
        self.constants.len() - 1
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_byte((value >> 8) as u8);
        self.write_byte(value as u8);
    }
}
