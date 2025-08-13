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
    Jump,
    // #[display("null")]
    // Null,
}

#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Number(f64),
    String(String),
}

#[derive(Debug)]
pub struct Chunk {
    pub code: Vec<u8>,
    pub constants: Vec<Value>,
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

    // Now returns a usize, which can't overflow on modern machines
    pub fn add_constant(&mut self, value: Value) -> usize {
        self.constants.push(value);
        self.constants.len() - 1
    }

    // A helper for writing 2-byte values
    pub fn write_u16(&mut self, value: u16) {
        self.write_byte((value >> 8) as u8); // High byte
        self.write_byte(value as u8); // Low byte
    }
}

use std::fmt;

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{}", n),
            Value::String(s) => write!(f, "{}", s),
            Value::Null => write!(f, "<null>"),
        }
    }
}
