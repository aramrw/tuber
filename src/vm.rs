use crate::bytecode::{Chunk, Opcode, Value};

pub struct VM {
    ip: usize,
    stack: Vec<Value>,
    chunk: Chunk,
}

impl VM {
    pub fn new(chunk: Chunk) -> Self {
        VM {
            ip: 0,
            stack: Vec::new(),
            chunk,
        }
    }

    pub fn run(&mut self) -> Result<(), String> {
        loop {
            let instruction = self.read_byte();

            match Opcode::from(instruction) {
                Opcode::OpReturn => return Ok(()),
                Opcode::OpConstant => {
                    let constant_index = self.read_byte() as usize;
                    let constant = self.chunk.constants[constant_index].clone();
                    self.stack.push(constant);
                },
                Opcode::OpAdd => self.binary_op(|a, b| a + b)?,
                Opcode::OpSubtract => self.binary_op(|a, b| a - b)?,
                Opcode::OpMultiply => self.binary_op(|a, b| a * b)?,
                Opcode::OpDivide => self.binary_op(|a, b| a / b)?,
                Opcode::OpNegate => {
                    let value = self.pop_number()?;
                    self.stack.push(Value::Number(-value));
                },
            }
        }
    }

    fn read_byte(&mut self) -> u8 {
        let byte = self.chunk.code[self.ip];
        self.ip += 1;
        byte
    }

    fn pop_number(&mut self) -> Result<f64, String> {
        match self.stack.pop() {
            Some(Value::Number(n)) => Ok(n),
            _ => Err("Expected a number on the stack".to_string()),
        }
    }

    fn binary_op<F>(&mut self, op: F) -> Result<(), String>
    where
        F: Fn(f64, f64) -> f64,
    {
        let b = self.pop_number()?;
        let a = self.pop_number()?;
        self.stack.push(Value::Number(op(a, b)));
        Ok(())
    }
}

impl From<u8> for Opcode {
    fn from(byte: u8) -> Self {
        match byte {
            0 => Opcode::OpConstant,
            1 => Opcode::OpAdd,
            2 => Opcode::OpSubtract,
            3 => Opcode::OpMultiply,
            4 => Opcode::OpDivide,
            5 => Opcode::OpNegate,
            6 => Opcode::OpReturn,
            _ => panic!("Invalid opcode"),
        }
    }
}
