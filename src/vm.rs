///! vm.rs
use num_traits::FromPrimitive;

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

            match Opcode::from_u8(instruction).ok_or(format!("Invalid opcode: {}", instruction))? {
                Opcode::Return => return Ok(()),
                Opcode::Constant => {
                    let constant_index = self.read_byte() as usize;
                    let constant = self.chunk.constants[constant_index].clone();
                    self.stack.push(constant);
                }
                Opcode::Constant16 => {
                    let high = self.read_byte() as u16;
                    let low = self.read_byte() as u16;
                    let constant_index = ((high << 8) | low) as usize; // Read and combine 2 bytes
                    let constant = self.chunk.constants[constant_index].clone();
                    self.stack.push(constant);
                }
                Opcode::Add => {
                    let b = self.stack.pop().ok_or("Stack underflow")?;
                    let a = self.stack.pop().ok_or("Stack underflow")?;
                    match (a, b) {
                        (Value::Number(a_num), Value::Number(b_num)) => {
                            self.stack.push(Value::Number(a_num + b_num));
                        }
                        (Value::String(a_str), Value::String(b_str)) => {
                            // Concatenate the two strings and push the result
                            let mut result = a_str;
                            result.push_str(&b_str);
                            self.stack.push(Value::String(result));
                        }
                        _ => {
                            return Err(
                                "Operands must be two numbers or two strings for addition."
                                    .to_string(),
                            );
                        }
                    }
                }
                Opcode::Subtract => self.binary_op(|a, b| a - b)?,
                Opcode::Multiply => self.binary_op(|a, b| a * b)?,
                Opcode::Divide => self.binary_op(|a, b| a / b)?,
                Opcode::Negate => {
                    let value = self.pop_number()?;
                    self.stack.push(Value::Number(-value));
                }
                Opcode::DefineGlobal => {
                    let constant_index = self.read_byte() as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self
                        .stack
                        .pop()
                        .ok_or("Stack underflow for global definition".to_string())?;
                    self.globals.insert(name, value);
                }
                Opcode::DefineGlobal16 => {
                    let high = self.read_byte() as u16;
                    let low = self.read_byte() as u16;
                    let constant_index = ((high << 8) | low) as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self
                        .stack
                        .pop()
                        .ok_or("Stack underflow for global definition".to_string())?;
                    self.globals.insert(name, value);
                }
                Opcode::SetGlobal => {
                    let constant_index = self.read_byte() as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self
                        .stack
                        .pop()
                        .ok_or("Stack underflow for global assignment".to_string())?;
                    if self.globals.contains_key(&name) {
                        self.globals.insert(name, value);
                    } else {
                        return Err(format!("Undefined variable '{}'", name));
                    }
                }
                Opcode::GetGlobal => {
                    let constant_index = self.read_byte() as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self
                        .globals
                        .get(&name)
                        .cloned()
                        .ok_or(format!("Undefined variable '{}'", name))?;
                    self.stack.push(value);
                }
                Opcode::GetGlobal16 => {
                    let high = self.read_byte() as u16;
                    let low = self.read_byte() as u16;
                    let constant_index = ((high << 8) | low) as usize;
                    let name = match &self.chunk.constants[constant_index] {
                        Value::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".to_string()),
                    };
                    let value = self
                        .globals
                        .get(&name)
                        .cloned()
                        .ok_or(format!("Undefined variable '{}'", name))?;
                    self.stack.push(value);
                }
                Opcode::Log => {
                    let value = self
                        .stack
                        .pop()
                        .ok_or("Stack underflow for Log operation".to_string())?;
                    println!("{}", value);
                }
                Opcode::Jump => {
                    // 1. Read the 16-bit address that follows the Jump instruction.
                    let address = self.read_u16() as usize;
                    // 2. Directly set the instruction pointer to the new address.
                    self.ip = address;
                }
                _ => {
                    unimplemented!("paperc hasn't implemented: {instruction}");
                }
            }
        }
    }

    fn read_u16(&mut self) -> u16 {
        let high = self.read_byte() as u16;
        let low = self.read_byte() as u16;
        (high << 8) | low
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
