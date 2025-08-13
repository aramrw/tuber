use crate::bytecode::{Chunk, Opcode, PrimitiveValue};
use num_traits::FromPrimitive;

use std::collections::HashMap;

pub struct VM {
    ip: usize,
    stack: Vec<PrimitiveValue>,
    pub chunk: Chunk,
    globals: HashMap<String, PrimitiveValue>,
}

impl VM {
    pub fn new(chunk: Chunk) -> Self {
        Self {
            ip: 0,
            stack: Vec::new(),
            chunk,
            globals: HashMap::new(),
        }
    }

    pub fn run(&mut self) -> Result<(), String> {
        loop {
            let instruction = self.read_byte();
            let opcode =
                Opcode::from_u8(instruction).ok_or(format!("Invalid opcode: {}", instruction))?;
            match opcode {
                Opcode::Return => return Ok(()),
                Opcode::Geq => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack
                        .push(PrimitiveValue::Number(if a >= b { 1.0 } else { 0.0 }));
                }
                Opcode::Constant => {
                    let idx = self.read_byte() as usize;
                    let v = self.chunk.constants[idx].clone();
                    self.stack.push(v);
                }
                Opcode::Constant16 => {
                    let hi = self.read_byte() as u16;
                    let lo = self.read_byte() as u16;
                    let idx = ((hi << 8) | lo) as usize;
                    let v = self.chunk.constants[idx].clone();
                    self.stack.push(v);
                }

                Opcode::Add => {
                    let b = self.stack.pop().ok_or("Stack underflow")?;
                    let a = self.stack.pop().ok_or("Stack underflow")?;
                    match (a, b) {
                        (PrimitiveValue::Number(a_n), PrimitiveValue::Number(b_n)) => {
                            self.stack.push(PrimitiveValue::Number(a_n + b_n))
                        }
                        (PrimitiveValue::String(a_s), PrimitiveValue::String(b_s)) => {
                            let mut r = a_s;
                            r.push_str(&b_s);
                            self.stack.push(PrimitiveValue::String(r));
                        }
                        _ => return Err("Operands must be two numbers or two strings for +".into()),
                    }
                }

                Opcode::Subtract => self.binary_op(|a, b| a - b)?,
                Opcode::Multiply => self.binary_op(|a, b| a * b)?,
                Opcode::Divide => self.binary_op(|a, b| a / b)?,

                Opcode::Negate => {
                    let v = self.pop_number()?;
                    self.stack.push(PrimitiveValue::Number(-v));
                }

                Opcode::DefineGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for define")?;
                    self.globals.insert(name, val);
                }

                Opcode::DefineGlobal16 => {
                    let hi = self.read_byte() as u16;
                    let lo = self.read_byte() as u16;
                    let idx = ((hi << 8) | lo) as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for define")?;
                    self.globals.insert(name, val);
                }

                Opcode::SetGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for set")?;
                    if self.globals.contains_key(&name) {
                        self.globals.insert(name, val);
                    } else {
                        return Err(format!("Undefined variable '{}'", name));
                    }
                }

                Opcode::SetGlobal16 => {
                    let hi = self.read_byte() as u16;
                    let lo = self.read_byte() as u16;
                    let idx = ((hi << 8) | lo) as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for set")?;
                    if self.globals.contains_key(&name) {
                        self.globals.insert(name, val);
                    } else {
                        return Err(format!("Undefined variable '{}'", name));
                    }
                }

                Opcode::GetGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self
                        .globals
                        .get(&name)
                        .cloned()
                        .ok_or(format!("Undefined variable '{}'", name))?;
                    self.stack.push(val);
                }

                Opcode::GetGlobal16 => {
                    let hi = self.read_byte() as u16;
                    let lo = self.read_byte() as u16;
                    let idx = ((hi << 8) | lo) as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self
                        .globals
                        .get(&name)
                        .cloned()
                        .ok_or(format!("Undefined variable '{}'", name))?;
                    self.stack.push(val);
                }

                Opcode::Log => {
                    let v = self.stack.pop().ok_or("Stack underflow for log")?;
                    println!("{}", v);
                }

                Opcode::Jump => {
                    let addr = self.read_u16() as usize;
                    self.ip = addr;
                }

                Opcode::JumpIfFalse => {
                    let addr = self.read_u16() as usize;
                    let cond = self.stack.pop().ok_or("Stack underflow for JumpIfFalse")?;
                    let is_false = match cond {
                        PrimitiveValue::Null => true,
                        PrimitiveValue::Number(n) => n == 0.0,
                        PrimitiveValue::String(s) => s.is_empty(),
                    };
                    if is_false {
                        self.ip = addr;
                    }
                }

                Opcode::Equal => {
                    let b = self.stack.pop().ok_or("Stack underflow")?;
                    let a = self.stack.pop().ok_or("Stack underflow")?;
                    let res = match (a, b) {
                        (PrimitiveValue::Number(a_n), PrimitiveValue::Number(b_n)) => a_n == b_n,
                        (PrimitiveValue::String(a_s), PrimitiveValue::String(b_s)) => a_s == b_s,
                        _ => false,
                    };
                    self.stack
                        .push(PrimitiveValue::Number(if res { 1.0 } else { 0.0 }));
                }

                Opcode::NotEqual => {
                    let b = self.stack.pop().ok_or("Stack underflow")?;
                    let a = self.stack.pop().ok_or("Stack underflow")?;
                    let res = match (a, b) {
                        (PrimitiveValue::Number(a_n), PrimitiveValue::Number(b_n)) => a_n != b_n,
                        (PrimitiveValue::String(a_s), PrimitiveValue::String(b_s)) => a_s != b_s,
                        _ => true,
                    };
                    self.stack
                        .push(PrimitiveValue::Number(if res { 1.0 } else { 0.0 }));
                }

                Opcode::Less => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack
                        .push(PrimitiveValue::Number(if a < b { 1.0 } else { 0.0 }));
                }

                Opcode::Greater => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack
                        .push(PrimitiveValue::Number(if a > b { 1.0 } else { 0.0 }));
                }
            }
        }
    }

    fn read_u16(&mut self) -> u16 {
        let hi = self.read_byte() as u16;
        let lo = self.read_byte() as u16;
        (hi << 8) | lo
    }

    fn read_byte(&mut self) -> u8 {
        let b = self.chunk.code[self.ip];
        self.ip += 1;
        b
    }

    fn pop_number(&mut self) -> Result<f64, String> {
        match self.stack.pop() {
            Some(PrimitiveValue::Number(n)) => Ok(n),
            _ => Err("Expected a number on the stack".into()),
        }
    }

    fn binary_op<F>(&mut self, op: F) -> Result<(), String>
    where
        F: Fn(f64, f64) -> f64,
    {
        let b = self.pop_number()?;
        let a = self.pop_number()?;
        self.stack.push(PrimitiveValue::Number(op(a, b)));
        Ok(())
    }
}
