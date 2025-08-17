use crate::bytecode::{EnumInstance, Function};

// The Heap now owns a single, unified list of all objects.
#[derive(Debug, Default, Clone)]
pub struct Heap {
    pub objects: Vec<Object>,
}

// Represents any value that lives on the heap.
#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    String(String),
    Function(Box<Function>),
    Enum(EnumInstance),
    Vector(Vec<crate::bytecode::Value>),
}

impl Heap {
    pub fn add_object(&mut self, object: Object) -> usize {
        self.objects.push(object);
        self.objects.len() - 1
    }
    pub fn drop_object(self) {}
}
