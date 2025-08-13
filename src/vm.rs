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
            // For debugging:
            // println!("Stack: {:?}", self.stack);
            // crate::bytecode::disassemble_instruction(&self.chunk, self.ip);

            let instruction = self.read_byte();
            let opcode =
                Opcode::from_u8(instruction).ok_or(format!("Invalid opcode: {}", instruction))?;

            match opcode {
                // --- NEW OPCODES for Scoping ---
                Opcode::Pop => {
                    self.stack.pop().ok_or("Stack underflow on Pop")?;
                }
                Opcode::GetLocal => {
                    let slot = self.read_byte() as usize;
                    let val = self.stack[slot].clone();
                    self.stack.push(val);
                }
                Opcode::GetLocal16 => {
                    let slot = self.read_u16() as usize;
                    let val = self.stack[slot].clone();
                    self.stack.push(val);
                }
                Opcode::SetLocal => {
                    let slot = self.read_byte() as usize;
                    let val = self
                        .stack
                        .last()
                        .ok_or("Stack underflow on SetLocal")?
                        .clone();
                    self.stack[slot] = val;
                }
                Opcode::SetLocal16 => {
                    let slot = self.read_u16() as usize;
                    let val = self
                        .stack
                        .last()
                        .ok_or("Stack underflow on SetLocal16")?
                        .clone();
                    self.stack[slot] = val;
                }

                // --- Existing Opcodes (with corrections) ---
                Opcode::Return => return Ok(()),
                Opcode::Constant => {
                    let idx = self.read_byte() as usize;
                    let v = self.chunk.constants[idx].clone();
                    self.stack.push(v);
                }
                Opcode::Constant16 => {
                    let idx = self.read_u16() as usize;
                    let v = self.chunk.constants[idx].clone();
                    self.stack.push(v);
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
                    let idx = self.read_u16() as usize;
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
                    // CORRECTED: Use last() instead of pop() to allow assignment expressions.
                    let val = self.stack.last().ok_or("Stack underflow for set")?.clone();
                    if self.globals.insert(name.clone(), val).is_none() {
                        // Revert if the key didn't exist, and error.
                        self.globals.remove(&name);
                        return Err(format!("Undefined variable '{}'", name));
                    }
                }
                Opcode::SetGlobal16 => {
                    let idx = self.read_u16() as usize;
                    let name = match &self.chunk.constants[idx] {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    // CORRECTED: Use last() instead of pop()
                    let val = self.stack.last().ok_or("Stack underflow for set")?.clone();
                    if self.globals.insert(name.clone(), val).is_none() {
                        self.globals.remove(&name);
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
                    let idx = self.read_u16() as usize;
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

                // --- Unchanged Opcodes ---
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
                Opcode::Log => {
                    // 1. Read the number of arguments that are on the stack.
                    let arg_count = self.read_byte() as usize;
                    if self.stack.len() < arg_count {
                        return Err("Stack underflow for log arguments".into());
                    }

                    // 2. The arguments are at the top of the stack.
                    // The format string is the first argument, so it's deepest on the stack.
                    let arg_start_index = self.stack.len() - arg_count;
                    let format_string_val = &self.stack[arg_start_index];

                    let mut format_string = match format_string_val {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("First argument to log must be a format string.".into()),
                    };

                    // 3. The actual values to format are the rest of the arguments.
                    let format_args = &self.stack[arg_start_index + 1..];

                    // 4. Simple formatting loop: find '{}' and replace with the next arg.
                    for arg in format_args {
                        // A simple implementation. A more robust one would handle {{ and }}.
                        if let Some(pos) = format_string.find("{}") {
                            let arg_str = format!("{}", arg);
                            format_string.replace_range(pos..pos + 2, &arg_str);
                        } else {
                            // More placeholders than arguments, stop.
                            break;
                        }
                    }

                    // 5. Print the final string.
                    println!("{}", format_string);

                    // 6. Pop all arguments (including the format string) off the stack.
                    for _ in 0..arg_count {
                        self.stack.pop();
                    }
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
                Opcode::Equal => { /* ... */ }
                Opcode::NotEqual => { /* ... */ }
                Opcode::Less => self.binary_op(|a, b| if a < b { 1.0 } else { 0.0 })?,
                Opcode::Greater => self.binary_op(|a, b| if a > b { 1.0 } else { 0.0 })?,
                Opcode::Geq => self.binary_op(|a, b| if a >= b { 1.0 } else { 0.0 })?,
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
