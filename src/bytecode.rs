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
}

#[derive(Debug, Clone, Display)]
pub enum PrimitiveValue {
    #[display("<null>")]
    Null,
    Number(f64),
    String(String),
}

#[derive(Debug)]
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
