use crate::SOURCE_CONTEXT;
use crate::bytecode::{EnumInstance, Function, Opcode, Value};
use crate::heap::{Heap, Object};
use miette::{NamedSource, SourceSpan};
use num_traits::FromPrimitive;
use rapidhash::fast::RapidHashMap as HashMap;
use thiserror::Error;

impl RuntimeError {
    pub fn stack_underflow(operation: Opcode, src: NamedSource<String>, span: SourceSpan) -> Self {
        RuntimeError::StackUnderflow {
            operation,
            src,
            span: span.into(),
        }
    }
}

#[derive(Error, Debug, miette::Diagnostic)]
#[error("Runtime Error")]
pub enum RuntimeError {
    #[error("Invalid instruction: {opcode:#04x}")]
    InvalidOpcode {
        opcode: u8,
        #[source_code]
        src: NamedSource<String>,
        #[label("At this instruction")]
        span: SourceSpan,
    },

    #[error("Type mismatch: {message}")]
    #[diagnostic(help("Operation can't be performed on the given types."))]
    TypeError {
        message: String,
        #[source_code]
        src: NamedSource<String>,
        // dynamic, read from `label` field.
        #[label("{label}")]
        span: SourceSpan,
        // We add a field to hold our dynamic message.
        label: String,
    },

    #[error("Stack underflow during '{operation}' operation")]
    StackUnderflow {
        operation: Opcode,
        #[source_code]
        src: NamedSource<String>,
        #[label("Operation failed here due to empty stack")]
        span: SourceSpan,
    },

    #[error("Undefined variable: '{name}'")]
    UndefinedVariable {
        name: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("Variable not found")]
        span: SourceSpan,
    },

    #[error("{message}")]
    GeneralError {
        message: String,
        #[source_code]
        src: NamedSource<String>,
        #[label("here")]
        span: SourceSpan,
    },
}

struct CallFrame {
    function: Box<Function>,
    ip: usize,
    stack_start: usize,
}

pub struct VM<'a> {
    frames: Vec<CallFrame>,
    stack: Vec<Value>,
    globals: HashMap<String, Value>,
    heap: &'a mut Heap,
}

impl<'a> VM<'a> {
    fn is_falsey(&self, value: &Value) -> bool {
        matches!(value, Value::Null | Value::Bool(false))
    }

    fn format_value(&self, value: &Value) -> String {
        match value {
            Value::Null => "null".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Float(n) => n.to_string(),
            Value::Object(idx) => match &self.heap.objects[*idx] {
                Object::String(s) => s.clone(),
                Object::Function(f) => format!("<fn {}>", f.name),
                Object::NativeFunction(_) => "<native fn>".to_string(),
                Object::Enum(instance) => {
                    format!(
                        "enum(tag: {}, payload: {})",
                        instance.tag,
                        self.format_value(&instance.payload)
                    )
                }
                Object::Vector(elements) => {
                    let formatted_elements: Vec<String> =
                        elements.iter().map(|val| self.format_value(val)).collect();
                    format!("[{}]", formatted_elements.join(", "))
                }
                Object::Class(class) => format!("<class {}>", class.name),
                Object::Instance(instance) => {
                    // Look up the class name from the heap using the stored index
                    if let Some(Object::Class(class_obj)) =
                        self.heap.objects.get(instance.class_idx)
                    {
                        format!("<{} instance>", class_obj.name)
                    } else {
                        "<unknown instance>".to_string()
                    }
                }
                // --- FIX: Handle EnumDef formatting ---
                Object::EnumDef(def) => format!("<enum def {}>", def.name),
            },
        }
    }

    pub fn new(main_function: Box<Function>, vm_heap: &'a mut Heap) -> Self {
        // The main script function is the first object we manage.
        let main_obj = Object::Function(main_function.clone());
        let main_obj_idx = vm_heap.add_object(main_obj);

        let mut stack = Vec::with_capacity(256);
        stack.push(Value::Object(main_obj_idx));

        // init stack_start for main script's frame
        let main_frame = CallFrame {
            function: main_function,
            ip: 0,
            stack_start: 1,
        };

        let mut frames = Vec::with_capacity(64);
        frames.push(main_frame);
        let mut vm = Self {
            frames,
            stack,
            globals: HashMap::default(),
            heap: vm_heap,
        };

        let abs_obj = Object::NativeFunction(|args| {
            // We expect exactly 1 argument, and it must be a Float
            if let Some(Value::Float(n)) = args.first() {
                Value::Float(n.abs()) // DO THE RUST MATH
            } else {
                Value::Null // Fallback if they pass a string or object
            }
        });
        let max_obj = Object::NativeFunction(|args| {
            // The `..` at the end tells Rust to ignore any extra arguments
            // if the user accidentally passed 3 or more.
            if let [Value::Float(a), Value::Float(b), ..] = args.as_slice() {
                Value::Float(a.max(*b)) // f64::max is built into Rust
            } else {
                Value::Null // Fallback if missing args or wrong types
            }
        });

        // 1. math::rand (Returns a random float between 0.0 and 1.0)
        let rand_obj = Object::NativeFunction(|_args| Value::Float(rand::random::<f64>()));
        let rand_idx = vm.heap.add_object(rand_obj);
        vm.globals
            .insert("rand::random".to_string(), Value::Object(rand_idx));

        // 2. core::clear_screen (Uses ANSI terminal codes to wipe the screen)
        let clear_obj = Object::NativeFunction(|_args| {
            print!("\x1B[2J\x1B[1;1H");
            Value::Null
        });
        let clear_idx = vm.heap.add_object(clear_obj);
        vm.globals
            .insert("core::clear_screen".to_string(), Value::Object(clear_idx));

        // 3. core::sleep (Pauses the VM thread for X milliseconds)
        let sleep_obj = Object::NativeFunction(|args| {
            if let [Value::Float(ms), ..] = args.as_slice() {
                std::thread::sleep(std::time::Duration::from_millis(*ms as u64));
            }
            Value::Null
        });
        let sleep_idx = vm.heap.add_object(sleep_obj);
        vm.globals
            .insert("core::sleep".to_string(), Value::Object(sleep_idx));

        let max_idx = vm.heap.add_object(max_obj); // (Note: fixed abs_obj typo here)
        vm.globals
            .insert("math::max".to_string(), Value::Object(max_idx));
        let abs_idx = vm.heap.add_object(abs_obj);
        vm.globals
            .insert("math::abs".to_string(), Value::Object(abs_idx));
        vm
    }

    fn error(&self, kind: RuntimeError) -> RuntimeError {
        kind
    }

    fn get_context(&self) -> (NamedSource<String>, SourceSpan) {
        let frame = self.frames.last().unwrap();
        // The IP points to the *next* instruction, so get the span of the one we just executed.
        let span = frame
            .function
            .chunk
            .spans
            .get(frame.ip - 1)
            .cloned()
            .unwrap_or_else(|| (0, 0).into());
        let context = SOURCE_CONTEXT.read();
        let src = if let Some(ctx) = context.as_ref() {
            NamedSource::new(&ctx.file_name, ctx.source.clone())
        } else {
            NamedSource::new("unknown", "".to_string())
        };
        (src, span)
    }

    pub fn run(&mut self) -> Result<(), RuntimeError> {
        loop {
            let frame = self.frames.last_mut().unwrap();
            let instruction = frame.function.chunk.code[frame.ip];
            frame.ip += 1;

            let opcode = Opcode::from_u8(instruction).ok_or_else(|| {
                let (src, span) = self.get_context();
                self.error(RuntimeError::InvalidOpcode {
                    opcode: instruction,
                    src,
                    span,
                })
            })?;

            match opcode {
                Opcode::Dup => {
                    let value = self.stack.last().cloned().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Dup, src, span))
                    })?;
                    self.stack.push(value);
                }
                Opcode::Leq => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(Value::Bool(a <= b));
                }
                Opcode::GetEnumTag => {
                    let enum_val = self.stack.last().cloned().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::GetEnumTag, src, span))
                    })?;
                    let Value::Object(idx) = enum_val else {
                        let (src, span) = self.get_context();
                        return Err(RuntimeError::stack_underflow(Opcode::GetEnumTag, src, span));
                    };
                    let Object::Enum(instance) = &self.heap.objects[idx] else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Can only get tags from enums.".into(),
                            src,
                            span,
                            label: "Expected an enum here".to_string(),
                        }));
                    };
                    self.stack.push(Value::Float(instance.tag as f64));
                }
                // --- FIX: Implement GetEnumPayload opcode ---
                Opcode::GetEnumPayload => {
                    let enum_val = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(
                            Opcode::GetEnumPayload,
                            src,
                            span,
                        ))
                    })?;
                    let Value::Object(idx) = enum_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Can only get payloads from enums.".into(),
                            src,
                            span,
                            label: "Expected an enum here".to_string(),
                        }));
                    };
                    // Clone the object from the heap to get ownership of the instance
                    let Object::Enum(instance) = self.heap.objects[idx].clone() else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Can only get payloads from enums.".into(),
                            src,
                            span,
                            label: "Expected an enum here".to_string(),
                        }));
                    };
                    self.stack.push(instance.payload);
                }
                Opcode::Call => {
                    let arg_count = self.read_byte() as usize;
                    let callee_pos = self.stack.len() - 1 - arg_count;
                    let callee_val = self.stack[callee_pos]; // This is a Value

                    let Value::Object(idx) = callee_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Can only call functions.".into(),
                            src,
                            span,
                            label: "Expected a function here".to_string(),
                        }));
                    };
                    let callee_obj = self.heap.objects[idx].clone();
                    match callee_obj {
                        Object::Function(function) => {
                            if function.arity != arg_count {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::GeneralError {
                                    message: format!(
                                        "Expected {} arguments, but got {}",
                                        function.arity, arg_count
                                    ),
                                    src,
                                    span,
                                }));
                            }

                            let new_frame = CallFrame {
                                function,
                                ip: 0,
                                stack_start: callee_pos + 1,
                            };
                            self.frames.push(new_frame);
                        }
                        // --- START FFI HIJACK ---
                        Object::NativeFunction(rust_func) => {
                            // 1. Gather the arguments off the stack into a Rust Vec
                            let mut args = Vec::with_capacity(arg_count);
                            for _ in 0..arg_count {
                                args.push(self.stack.pop().unwrap());
                            }
                            args.reverse(); // Ensure left-to-right order

                            // 2. Pop the function pointer itself off the stack
                            self.stack.pop();

                            // 3. Execute the native Rust function
                            let result = rust_func(args);

                            // 4. Push the result back onto the paxlang stack
                            self.stack.push(result);
                        }
                        // --- END FFI HIJACK ---
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Can only call functions.".into(),
                                src,
                                span,
                                label: "Expected a function here".to_string(),
                            }));
                        }
                    }
                }
                Opcode::NewInstance => {
                    let class_val = self.stack.pop().unwrap(); // Should be safe if compiler is correct
                    let Value::Object(class_idx) = class_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Cannot instantiate a non-class type.".into(),
                            src,
                            span,
                            label: "Expected a class here".to_string(),
                        }));
                    };

                    // Also check if the object at that index is actually a Class
                    if !matches!(&self.heap.objects[class_idx], Object::Class(_)) {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Cannot instantiate a non-class type.".into(),
                            src,
                            span,
                            label: "Expected a class here".to_string(),
                        }));
                    }

                    let new_instance = Object::Instance(crate::heap::ObjectInstance {
                        class_idx,
                        fields: HashMap::default(),
                    });

                    let instance_idx = self.heap.add_object(new_instance);
                    self.stack.push(Value::Object(instance_idx));
                }
                Opcode::GetField => {
                    let const_idx = self.read_byte() as usize; // Or read_u16
                    let field_name_val = self.read_constant(const_idx).clone();

                    let instance_val = self.stack.pop().unwrap();

                    let Value::Object(instance_idx) = instance_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Only instances have fields.".into(),
                            src,
                            span,
                            label: "This is not an instance".to_string(),
                        }));
                    };
                    let Value::Object(field_name_obj_idx) = field_name_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::GeneralError {
                            message: "Compiler error: field name was not a string constant.".into(),
                            src,
                            span,
                        }));
                    };

                    let field_name = if let Object::String(s) =
                        &self.heap.objects[field_name_obj_idx]
                    {
                        s
                    } else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::GeneralError {
                            message: "Compiler error: field name was not a string constant.".into(),
                            src,
                            span,
                        }));
                    };

                    if let Object::Instance(instance) = &self.heap.objects[instance_idx] {
                        let value = instance
                            .fields
                            .get(field_name)
                            .cloned()
                            .unwrap_or(Value::Null);
                        self.stack.push(value);
                    } else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Only instances have fields.".into(),
                            src,
                            span,
                            label: "This is not an instance".to_string(),
                        }));
                    }
                }
                Opcode::SetField => {
                    let const_idx = self.read_byte() as usize; // Or read_u16
                    let field_name_val = self.read_constant(const_idx).clone();

                    // The stack has [..., instance, value]
                    let value_to_set = self.stack.pop().unwrap();
                    let instance_val = self.stack.pop().unwrap();

                    let Value::Object(instance_idx) = instance_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Only instances have fields.".into(),
                            src,
                            span,
                            label: "This is not an instance".to_string(),
                        }));
                    };
                    let Value::Object(field_name_obj_idx) = field_name_val else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::GeneralError {
                            message: "Compiler error: field name was not a string constant.".into(),
                            src,
                            span,
                        }));
                    };

                    let field_name = if let Object::String(s) =
                        &self.heap.objects[field_name_obj_idx]
                    {
                        s.clone()
                    } else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::GeneralError {
                            message: "Compiler error: field name was not a string constant.".into(),
                            src,
                            span,
                        }));
                    };

                    if let Object::Instance(instance) = &mut self.heap.objects[instance_idx] {
                        instance.fields.insert(field_name, value_to_set);

                        // --- THE FIX ---
                        // Was: self.stack.push(value_to_set);
                        // Now, push the INSTANCE back onto the stack, not the value.
                        self.stack.push(instance_val);
                    } else {
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::TypeError {
                            message: "Only instances have fields.".into(),
                            src,
                            span,
                            label: "This is not an instance".to_string(),
                        }));
                    }
                }
                Opcode::BuildEnum => {
                    let tag = self.read_byte();

                    let payload = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        return self.error(RuntimeError::stack_underflow(
                            Opcode::BuildEnum,
                            src,
                            span,
                        ));
                    })?;

                    // 3. Create the instance and wrap it in an `Object`.
                    let instance = EnumInstance { tag, payload };
                    let enum_object = Object::Enum(instance);

                    // 4. Allocate it on the heap.
                    let object_idx = self.heap.add_object(enum_object);

                    // 5. Push the `Value::Object` pointer back onto the stack.
                    self.stack.push(Value::Object(object_idx));
                }
                Opcode::Pop => {
                    self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Pop, src, span))
                    })?;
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
                        .pop()
                        .ok_or_else(|| {
                            let (src, span) = self.get_context();
                            self.error(RuntimeError::stack_underflow(Opcode::SetLocal, src, span))
                        })?
                        .clone();
                    self.stack[frame.stack_start + slot] = val;
                }
                Opcode::SetLocal16 => {
                    let slot = self.read_u16() as usize;
                    let frame = self.frames.last().unwrap();
                    let val = self
                        .stack
                        .pop()
                        .ok_or_else(|| {
                            let (src, span) = self.get_context();
                            self.error(RuntimeError::stack_underflow(Opcode::SetLocal16, src, span))
                        })?
                        .clone();
                    self.stack[frame.stack_start + slot] = val;
                }
                Opcode::Return => {
                    let return_value = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Return, src, span))
                    })?;
                    let frame = self.frames.pop().unwrap();
                    if self.frames.is_empty() {
                        return Ok(());
                    }
                    // truncate the stack to the position of the function object,
                    // removing it and its args.
                    self.stack.truncate(frame.stack_start - 1);
                    self.stack.push(return_value);
                }
                Opcode::Constant => {
                    let idx = self.read_byte() as usize;
                    let frame = self.frames.last().unwrap();
                    let consts = &frame.function.chunk.constants;
                    // BAD: compiler panic
                    let Some(value) = consts.get(idx) else {
                        let message =
                            format!("tried to index at [idx] but len is {}", consts.len());
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::GeneralError { message, src, span }));
                    };
                    self.stack.push(*value);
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
                        Value::Object(idx) => {
                            if let Object::String(s) = &self.heap.objects[*idx] {
                                s.clone()
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Expected string as global name".into(),
                                    src,
                                    span,
                                    label: "Expected a string here".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Expected string as global name".into(),
                                src,
                                span,
                                label: "Expected a string here".to_string(),
                            }));
                        }
                    };
                    let val = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(
                            Opcode::DefineGlobal,
                            src,
                            span,
                        ))
                    })?;
                    self.globals.insert(name, val);
                }
                Opcode::DefineGlobal16 => {
                    let idx = self.read_u16() as usize;
                    let name = match self.read_constant(idx) {
                        Value::Object(idx) => {
                            if let Object::String(s) = &self.heap.objects[*idx] {
                                s.clone()
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Expected string as global name".into(),
                                    src,
                                    span,
                                    label: "Expected a string here".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Expected string as global name".into(),
                                src,
                                span,
                                label: "Expected a string here".to_string(),
                            }));
                        }
                    };
                    let val = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(
                            Opcode::DefineGlobal16,
                            src,
                            span,
                        ))
                    })?;
                    self.globals.insert(name, val);
                }
                Opcode::SetGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match self.read_constant(idx) {
                        Value::Object(idx) => {
                            if let Object::String(s) = &self.heap.objects[*idx] {
                                s.clone()
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Expected string as global name".into(),
                                    src,
                                    span,
                                    label: "Expected a string here".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Expected string as global name".into(),
                                src,
                                span,
                                label: "Expected a string here".to_string(),
                            }));
                        }
                    };
                    // --- FIX: Use .last().cloned() to PEEK instead of POP ---
                    let val = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::SetGlobal, src, span))
                    })?;
                    if self.globals.insert(name.clone(), val).is_none() {
                        self.globals.remove(&name);
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::UndefinedVariable {
                            name,
                            src,
                            span,
                        }));
                    }
                }
                Opcode::SetGlobal16 => {
                    let idx = self.read_u16() as usize;
                    let name = match self.read_constant(idx) {
                        Value::Object(idx) => {
                            if let Object::String(s) = &self.heap.objects[*idx] {
                                s.clone()
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Expected string as global name".into(),
                                    src,
                                    span,
                                    label: "Expected a string here".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Expected string as global name".into(),
                                src,
                                span,
                                label: "Expected a string here".to_string(),
                            }));
                        }
                    };
                    // --- FIX: Use .last().cloned() to PEEK instead of POP ---
                    let val = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(
                            Opcode::SetGlobal16,
                            src,
                            span,
                        ))
                    })?;
                    if self.globals.insert(name.clone(), val).is_none() {
                        self.globals.remove(&name);
                        let (src, span) = self.get_context();
                        return Err(self.error(RuntimeError::UndefinedVariable {
                            name,
                            src,
                            span,
                        }));
                    }
                }
                Opcode::GetGlobal => {
                    let idx = self.read_byte() as usize;
                    let name = match self.read_constant(idx) {
                        Value::Object(idx) => {
                            if let Object::String(s) = &self.heap.objects[*idx] {
                                s.clone()
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Expected string as global name".into(),
                                    src,
                                    span,
                                    label: "Expected a string here".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Expected string as global name".into(),
                                src,
                                span,
                                label: "Expected a string here".to_string(),
                            }));
                        }
                    };
                    let val = self.globals.get(&name).cloned().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::UndefinedVariable {
                            name: name.clone(),
                            src,
                            span,
                        })
                    })?;
                    self.stack.push(val);
                }
                Opcode::GetGlobal16 => {
                    let idx = self.read_u16() as usize;
                    let name = match self.read_constant(idx) {
                        Value::Object(idx) => {
                            if let Object::String(s) = &self.heap.objects[*idx] {
                                s.clone()
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Expected string as global name".into(),
                                    src,
                                    span,
                                    label: "Expected a string here".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Expected string as global name".into(),
                                src,
                                span,
                                label: "Expected a string here".to_string(),
                            }));
                        }
                    };
                    let val = self.globals.get(&name).cloned().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::UndefinedVariable {
                            name: name.clone(),
                            src,
                            span,
                        })
                    })?;
                    self.stack.push(val);
                }

                Opcode::Add => {
                    let b = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Add, src, span))
                    })?;
                    let a = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Add, src, span))
                    })?;
                    match (a, b) {
                        (Value::Float(a_n), Value::Float(b_n)) => {
                            self.stack.push(Value::Float(a_n + b_n))
                        }
                        (Value::Object(a_idx), Value::Object(b_idx)) => {
                            if let (Object::String(a_s), Object::String(b_s)) =
                                (&self.heap.objects[a_idx], &self.heap.objects[b_idx])
                            {
                                let mut r = a_s.clone();
                                r.push_str(b_s);
                                let new_obj = Object::String(r);
                                let new_obj_idx = self.heap.add_object(new_obj);
                                self.stack.push(Value::Object(new_obj_idx));
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Cannot apply '+' operator to these types".into(),
                                    src,
                                    span,
                                    label: "Expected two strings here".to_string(),
                                }));
                            }
                        }
                        (l, r) => {
                            let (src, span) = self.get_context();
                            let message = format!(
                                "Cannot apply '+' operator to '{}' & '{}'",
                                l.type_name(),
                                r.type_name()
                            );

                            let label = format!(
                                "Cannot add a '{}' to a '{}'",
                                r.type_name(),
                                l.type_name()
                            );

                            return Err(self.error(RuntimeError::TypeError {
                                message,
                                src,
                                span,
                                label,
                            }));
                        }
                    }
                }
                Opcode::Index => {
                    let index_val = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::GeneralError {
                            message: "Stack underflow for index value".into(),
                            src,
                            span,
                        })
                    })?;
                    let callee = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::GeneralError {
                            message: "Stack underflow for index callee".into(),
                            src,
                            span,
                        })
                    })?;

                    match (callee, index_val) {
                        (Value::Object(s_idx), Value::Float(n)) => {
                            if let Object::String(s) = &self.heap.objects[s_idx] {
                                let idx = n as usize;
                                if let Some(c) = s.chars().nth(idx) {
                                    let new_obj = Object::String(c.to_string());
                                    let new_obj_idx = self.heap.add_object(new_obj);
                                    self.stack.push(Value::Object(new_obj_idx));
                                } else {
                                    let (src, span) = self.get_context();
                                    return Err(self.error(RuntimeError::GeneralError {
                                        message: format!("Index {idx} out of bounds for string"),
                                        src,
                                        span,
                                    }));
                                }
                            } else {
                                let (src, span) = self.get_context();
                                return Err(self.error(RuntimeError::TypeError {
                                    message: "Can only index strings with numbers for now.".into(),
                                    src,
                                    span,
                                    label: "This type cannot be indexed".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let (src, span) = self.get_context();
                            return Err(self.error(RuntimeError::TypeError {
                                message: "Can only index strings with numbers".into(),
                                src,
                                span,
                                label: "This type cannot be indexed".to_string(),
                            }));
                        }
                    }
                }
                Opcode::Multiply => self.binary_op(|a, b| a * b)?,
                Opcode::Divide => self.binary_op(|a, b| a / b)?,
                Opcode::Negate => {
                    let v = self.pop_number()?;
                    self.stack.push(Value::Float(-v));
                }
                Opcode::Subtract => self.binary_op(|a, b| a - b)?,
                Opcode::Log => {
                    let arg_count = self.read_byte() as usize;
                    if arg_count == 0 {
                        println!(); // log() with no arguments prints a newline
                        self.stack.push(Value::Null);
                        // No need to truncate the stack since it's empty of args
                        continue;
                    }

                    let arg_start_index = self.stack.len() - arg_count;
                    let format_arg = &self.stack[arg_start_index];
                    let mut did_format = false;

                    // Check if the first argument is a string object
                    if let Value::Object(idx) = format_arg {
                        if let Object::String(format_str) = &self.heap.objects[*idx] {
                            // Only attempt formatting if there are arguments to format
                            if arg_count > 1 {
                                let mut result = String::new();
                                let mut parts = format_str.split("{}");
                                let mut args = self.stack[arg_start_index + 1..].iter();

                                // Append the first part of the string (before any placeholder)
                                if let Some(first_part) = parts.next() {
                                    result.push_str(first_part);
                                }

                                // Iterate over the remaining parts, interleaving them with arguments
                                for part in parts {
                                    if let Some(arg_val) = args.next() {
                                        // An argument exists for this placeholder
                                        result.push_str(&self.format_value(arg_val));
                                    } else {
                                        // Not enough arguments, so put the placeholder back
                                        result.push_str("{}");
                                    }
                                    result.push_str(part);
                                }

                                println!("{}", result);
                                did_format = true;
                            }
                        }
                    }

                    // Fallback: If no formatting was done, just join arguments with spaces
                    if !did_format {
                        let mut output_parts = Vec::with_capacity(arg_count);
                        for i in 0..arg_count {
                            let value_str = self.format_value(&self.stack[arg_start_index + i]);
                            output_parts.push(value_str);
                        }
                        println!("{}", output_parts.join(" "));
                    }

                    // Pop the arguments off the stack and push the return value
                    self.stack.truncate(arg_start_index);
                    self.stack.push(Value::Null);
                }
                Opcode::Jump => {
                    let addr = self.read_u16() as usize;
                    self.frames.last_mut().unwrap().ip = addr;
                }
                Opcode::JumpIfFalse => {
                    let addr = self.read_u16() as usize;
                    let cond = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(
                            Opcode::JumpIfFalse,
                            src,
                            span,
                        ))
                    })?;

                    let is_false = self.is_falsey(&cond);

                    if is_false {
                        self.frames.last_mut().unwrap().ip = addr;
                    }
                }
                Opcode::Equal => {
                    let b = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Equal, src, span))
                    })?;
                    let a = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Equal, src, span))
                    })?;
                    self.stack.push(Value::Bool(a == b));
                }
                Opcode::NotEqual => {
                    let b = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::NotEqual, src, span))
                    })?;
                    let a = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::NotEqual, src, span))
                    })?;
                    self.stack.push(Value::Bool(a != b));
                }
                Opcode::Not => {
                    let value = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::Not, src, span))
                    })?;
                    let is_falsey = self.is_falsey(&value);
                    self.stack.push(Value::Bool(is_falsey));
                }
                Opcode::Less => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(Value::Bool(a < b));
                }
                Opcode::Greater => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(Value::Bool(a > b));
                }
                Opcode::Geq => {
                    let b = self.pop_number()?;
                    let a = self.pop_number()?;
                    self.stack.push(Value::Bool(a >= b));
                }
                Opcode::TypeOf => {
                    let value = self.stack.pop().ok_or_else(|| {
                        let (src, span) = self.get_context();
                        self.error(RuntimeError::stack_underflow(Opcode::TypeOf, src, span))
                    })?;
                    let type_name = value.type_name();
                    let new_obj = Object::String(type_name.to_string());
                    let new_obj_idx = self.heap.add_object(new_obj);
                    self.stack.push(Value::Object(new_obj_idx));
                }
                Opcode::BuildVector => {
                    let num_elements = self.read_byte() as usize;
                    let mut elements = Vec::with_capacity(num_elements);
                    for _ in 0..num_elements {
                        elements.push(self.stack.pop().ok_or_else(|| {
                            let (src, span) = self.get_context();
                            self.error(RuntimeError::stack_underflow(
                                Opcode::BuildVector,
                                src,
                                span,
                            ))
                        })?);
                    }
                    // Elements were popped in reverse order
                    elements.reverse();

                    let new_vector_obj = Object::Vector(elements);
                    let obj_idx = self.heap.add_object(new_vector_obj);
                    self.stack.push(Value::Object(obj_idx));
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

    fn read_constant(&self, const_idx: usize) -> &Value {
        let frame = self.frames.last().unwrap();
        &frame.function.chunk.constants[const_idx]
    }

    fn pop_number(&mut self) -> Result<f64, RuntimeError> {
        match self.stack.pop() {
            Some(Value::Float(n)) => Ok(n),
            _ => {
                let (src, span) = self.get_context();
                Err(self.error(RuntimeError::TypeError {
                    message: "Expected a number on the stack".into(),
                    src,
                    span,
                    label: "Expected a number here".to_string(),
                }))
            }
        }
    }

    fn binary_op<F>(&mut self, op: F) -> Result<(), RuntimeError>
    where
        F: Fn(f64, f64) -> f64,
    {
        let b = self.pop_number()?;
        let a = self.pop_number()?;
        self.stack.push(Value::Float(op(a, b)));
        Ok(())
    }
}
