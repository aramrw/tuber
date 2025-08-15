'''# Refactoring Plan: Making `PrimitiveValue` `Copy`

This document outlines the plan to refactor the `PrimitiveValue` enum to make it a `Copy` type. This change will improve performance and simplify memory management in the Paperc compiler and VM.

## The Problem

The current `PrimitiveValue` enum in `src/bytecode.rs` is defined as follows:

```rust
#[derive(Debug, Clone, PartialEq, Display)]
pub enum PrimitiveValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    #[display("<fn {name}>", name = "_0.name")]
    Function(Box<Function>),
}
```

The `String(String)` and `Function(Box<Function>)` variants prevent this enum from being a `Copy` type. This means that whenever a `PrimitiveValue` is moved, a new copy of the string or function data is created. This is inefficient, especially for large strings and functions.

## The Solution

