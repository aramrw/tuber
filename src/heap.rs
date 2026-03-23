use rapidhash::fast::RapidHashMap as HashMap;

use crate::{
    Value,
    bytecode::{EnumInstance, Function},
};

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDefinition {
    pub name: String,
    pub variants: HashMap<String, u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    String(String),
    Function(Box<Function>),
    Enum(EnumInstance),
    Vector(Vec<crate::bytecode::Value>),
    Class(ObjectClass),
    Instance(ObjectInstance),
    EnumDef(EnumDefinition),
    NativeFunction(fn(Vec<crate::bytecode::Value>) -> crate::bytecode::Value),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectClass {
    pub name: String,
    // We can store field names for runtime checks later.
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectInstance {
    /// a pointer to the objectclass on the heap
    pub class_idx: usize,
    pub fields: HashMap<String, Value>,
}

// The Heap now owns a single, unified list of all objects.
#[derive(Debug, Default, Clone)]
pub struct Heap {
    pub objects: Vec<Object>,
}

impl Heap {
    pub fn add_object(&mut self, object: Object) -> usize {
        self.objects.push(object);
        self.objects.len() - 1
    }
    pub fn drop_object(self) {}
}
