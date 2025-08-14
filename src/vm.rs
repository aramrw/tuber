use crate::bytecode::{Chunk, Function, Opcode, PrimitiveValue};
use num_traits::FromPrimitive;
use std::collections::HashMap;

struct CallFrame {
    function: Box<Function>,
    ip: usize,
    stack_start: usize,
}

pub struct VM {
    frames: Vec<CallFrame>,
    stack: Vec<PrimitiveValue>,
    globals: HashMap<String, PrimitiveValue>,
}

impl VM {
    pub fn new(function: Box<Function>) -> Self {
        let mut stack = Vec::with_capacity(256);
        stack.push(PrimitiveValue::Function(function.clone()));

        let main_frame = CallFrame {
            function,
            ip: 0,
            stack_start: 0,
        };

        let mut frames = Vec::with_capacity(64);
        frames.push(main_frame);

        Self {
            frames,
            stack,
            globals: HashMap::new(),
        }
    }

    pub fn run(&mut self) -> Result<(), String> {
        loop {
            let frame = self.frames.last_mut().unwrap();
            let instruction = frame.function.chunk.code[frame.ip];
            frame.ip += 1;

            let opcode =
                Opcode::from_u8(instruction).ok_or(format!("Invalid opcode: {}", instruction))?;

            match opcode {
                Opcode::Call => {
                    let arg_count = self.read_byte() as usize;
                    let callee_pos = self.stack.len() - 1 - arg_count;
                    let callee = self.stack[callee_pos].clone();
                    if let PrimitiveValue::Function(function) = callee {
                        if function.arity != arg_count {
                            return Err(format!(
                                "Expected {} arguments, but got {}",
                                function.arity, arg_count
                            ));
                        }
                        let new_frame = CallFrame {
                            function,
                            ip: 0,
                            stack_start: callee_pos,
                        };
                        self.frames.push(new_frame);
                    } else {
                        return Err("Can only call functions and classes.".into());
                    }
                }
                Opcode::Pop => {
                    self.stack.pop().ok_or("Stack underflow on Pop")?;
                }
                Opcode::GetLocal => {
                    let slot = self.read_byte() as usize;
                    let frame = self.frames.last().unwrap();
                    let val = self.stack[frame.stack_start + slot].clone();
                    self.stack.push(val);
                }
                Opcode::GetLocal16 => {
                    let slot = self.read_u16() as usize;
                    let frame = self.frames.last().unwrap();
                    let val = self.stack[frame.stack_start + slot].clone();
                    self.stack.push(val);
                }
                Opcode::SetLocal => {
                    let slot = self.read_byte() as usize;
                    let frame = self.frames.last().unwrap();
                    let val = self
                        .stack
                        .last()
                        .ok_or("Stack underflow on SetLocal")?
                        .clone();
                    self.stack[frame.stack_start + slot] = val;
                }
                Opcode::SetLocal16 => {
                    let slot = self.read_u16() as usize;
                    let frame = self.frames.last().unwrap();
                    let val = self
                        .stack
                        .last()
                        .ok_or("Stack underflow on SetLocal16")?
                        .clone();
                    self.stack[frame.stack_start + slot] = val;
                }
                Opcode::Return => {
                    let return_value = self.stack.pop().ok_or("Stack underflow on return")?;
                    let frame = self.frames.pop().unwrap();
                    if self.frames.is_empty() {
                        return Ok(());
                    }
                    self.stack.truncate(frame.stack_start);
                    self.stack.push(return_value);
                }
                Opcode::Constant => {
                    let idx = self.read_byte() as usize;
                    let frame = self.frames.last().unwrap();
                    let v = frame.function.chunk.constants[idx].clone();
                    self.stack.push(v);
                }
                Opcode::Constant16 => {
                    let idx = self.read_u16() as usize;
                    let frame = self.frames.last().unwrap();
                    let v = frame.function.chunk.constants[idx].clone();
                    self.stack.push(v);
                }
                Opcode::DefineGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match self.read_constant(idx) {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for define")?;
                    self.globals.insert(name, val);
                }
                Opcode::DefineGlobal16 => {
                    let idx = self.read_u16() as usize;
                    let name = match self.read_constant(idx) {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for define")?;
                    self.globals.insert(name, val);
                }
                Opcode::SetGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match self.read_constant(idx) {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for set")?;
                    if self.globals.insert(name.clone(), val).is_none() {
                        self.globals.remove(&name);
                        return Err(format!("Undefined variable '{}'", name));
                    }
                }
                Opcode::SetGlobal16 => {
                    let idx = self.read_u16() as usize;
                    let name = match self.read_constant(idx) {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("Expected string as global name".into()),
                    };
                    let val = self.stack.pop().ok_or("Stack underflow for set")?;
                    if self.globals.insert(name.clone(), val).is_none() {
                        self.globals.remove(&name);
                        return Err(format!("Undefined variable '{}'", name));
                    }
                }
                Opcode::GetGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match self.read_constant(idx) {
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
                    let name = match self.read_constant(idx) {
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
                    let arg_count = self.read_byte() as usize;
                    if self.stack.len() < arg_count {
                        return Err("Stack underflow for log arguments".into());
                    }
                    let arg_start_index = self.stack.len() - arg_count;
                    let format_string_val = &self.stack[arg_start_index];
                    let mut format_string = match format_string_val {
                        PrimitiveValue::String(s) => s.clone(),
                        _ => return Err("First argument to log must be a format string.".into()),
                    };
                    let format_args = &self.stack[arg_start_index + 1..];
                    for arg in format_args {
                        if let Some(pos) = format_string.find("{}") {
                            let arg_str = format!("{:?}", arg);
                            format_string.replace_range(pos..pos + 2, &arg_str);
                        } else {
                            break;
                        }
                    }
                    println!("{}", format_string);
                    for _ in 0..arg_count {
                        self.stack.pop();
                    }
                }
                Opcode::Jump => {
                    let addr = self.read_u16() as usize;
                    self.frames.last_mut().unwrap().ip = addr;
                }
                Opcode::JumpIfFalse => {
                    let addr = self.read_u16() as usize;
                    let cond = self.stack.pop().ok_or("Stack underflow for JumpIfFalse")?;

                    // NEW, STRICTER TRUTHINESS RULES
                    let is_false = match cond {
                        // Only null and the boolean false are "falsey".
                        PrimitiveValue::Null => true,
                        PrimitiveValue::Boolean(b) => !b,

                        // Everything else is "truthy".
                        PrimitiveValue::Number(_) => false,
                        PrimitiveValue::String(_) => false,
                        PrimitiveValue::Function(_) => false,
                    };

                    if is_false {
                        self.frames.last_mut().unwrap().ip = addr;
                    }
                }
                Opcode::Equal => {
                    let b = self.stack.pop().ok_or("Stack underflow")?;
                    let a = self.stack.pop().ok_or("Stack underflow")?;
                    self.stack.push(PrimitiveValue::Boolean(a == b));
                }
                Opcode::NotEqual => {
                    let b = self.stack.pop().ok_or("Stack underflow")?;
                    let a = self.stack.pop().ok_or("Stack underflow")?;
                    self.stack.push(PrimitiveValue::Boolean(a != b));
                }
                Opcode::Less => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(PrimitiveValue::Boolean(a < b));
                }
                Opcode::Greater => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(PrimitiveValue::Boolean(a > b));
                }
                Opcode::Geq => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(PrimitiveValue::Boolean(a >= b));
                }
            }
        }
    }

    fn read_u16(&mut self) -> u16 {
        let frame = self.frames.last_mut().unwrap();
        let hi = frame.function.chunk.code[frame.ip] as u16;
        frame.ip += 1;
        let lo = frame.function.chunk.code[frame.ip] as u16;
        frame.ip += 1;
        (hi << 8) | lo
    }

    fn read_byte(&mut self) -> u8 {
        let frame = self.frames.last_mut().unwrap();
        let b = frame.function.chunk.code[frame.ip];
        frame.ip += 1;
        b
    }

    fn read_constant(&self, const_idx: usize) -> &PrimitiveValue {
        let frame = self.frames.last().unwrap();
        &frame.function.chunk.constants[const_idx]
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
