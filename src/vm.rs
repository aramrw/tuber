use crate::bytecode::{Chunk, Opcode, Value};

use std::collections::HashMap;

pub struct VM {
    ip: usize,
    stack: Vec<Value>,
    chunk: Chunk,
    globals: HashMap<String, Value>,
}

impl VM {
    pub fn new(chunk: Chunk) -> Self {
        VM {
            ip: 0,
            stack: Vec::new(),
            chunk,
            globals: HashMap::new(),
        }
    }

    pub fn run(&mut self) -> Result<(), String> {
        loop {
            let instruction = self.read_byte();

            match Opcode::from(instruction) {
                Opcode::Return => return Ok(()),
                Opcode::Constant => {
                    let constant_index = self.read_byte() as usize;
                    let constant = self.chunk.constants[constant_index].clone();
                    self.stack.push(constant);
                },
                Opcode::Add => self.binary_op(|a, b| a + b)?,
                Opcode::Subtract => self.binary_op(|a, b| a - b)?,
                Opcode::Multiply => self.binary_op(|a, b| a * b)?,
                Opcode::Divide => self.binary_op(|a, b| a / b)?,
                Opcode::Negate => {
                    let value = self.pop_number()?;
                    self.stack.push(Value::Number(-value));
                },
                Opcode::DefineGlobal => {
                    let constant_index = self.read_byte() as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self.stack.pop().ok_or("Stack underflow for global definition".to_string())?;
                    self.globals.insert(name, value);
                },
                Opcode::SetGlobal => {
                    let constant_index = self.read_byte() as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self.stack.pop().ok_or("Stack underflow for global assignment".to_string())?;
                    if self.globals.contains_key(&name) {
                        self.globals.insert(name, value);
                    } else {
                        return Err(format!("Undefined variable '{}'", name));
                    }
                },
                Opcode::GetGlobal => {
                    let constant_index = self.read_byte() as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self.globals.get(&name).cloned().ok_or(format!("Undefined variable '{}'", name))?;
                    self.stack.push(value);
                },
                Opcode::Log => {
                    let value = self.stack.pop().ok_or("Stack underflow for Log operation".to_string())?;
                    println!("{:?}", value);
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
            0 => Opcode::Constant,
            1 => Opcode::Add,
            2 => Opcode::Subtract,
            3 => Opcode::Multiply,
            4 => Opcode::Divide,
            5 => Opcode::Negate,
            6 => Opcode::Return,
            7 => Opcode::DefineGlobal,
            8 => Opcode::SetGlobal,
            9 => Opcode::GetGlobal,
            10 => Opcode::Log,
            _ => panic!("Invalid opcode"),
        }
    }
}
