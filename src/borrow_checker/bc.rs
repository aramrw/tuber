// in borrow_checker/bc.rs

use rapidhash::fast::{RapidHashMap as HashMap, RapidHashSet as HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnershipState {
    /// Scope owns the value. It is responsible for freeing it.
    Owned,
    /// Variable's ownership was given away. It should not be freed by this scope.
    Moved,
    /// This variable is a reference. It owns nothing.
    Reference,
}

/// State for each variable
#[derive(Debug, Clone, Copy)]
pub struct VariableInfo {
    pub state: OwnershipState,
    /// simple flag. if this variable (which must be `owned`) ever has
    /// a reference taken from it that we can't track, we set this to true.
    /// this means it can no longer be safely freed
    /// 
    /// if we are aware of this during static analysis, wrap it in a ptr 
    /// if found during runtime, it must be leaked for now
    ///
    /// FUTURE NOTE:
    ///     there may be something the user can put 
    ///     similar to lifetime annotations (but very simplified)
    pub untraceable: bool,
}

// A scope is just a map from a variable name (String) to its current state.
type Scope = HashMap<String, VariableInfo>;

/// The main BorrowChecker struct.
/// Reference engine the compiler uses for static reference analysis (borrow checking) 
///
/// As it walks the code (the AST), methods on this struct will report what they find
#[derive(Debug, Default, Clone)]
pub struct BorrowChecker {
    /// A stack of scopes. The top of the stack is the current scope.
    /// When we enter a function or a block, we push a new Scope.
    /// When we leave, we pop it.
    scopes: Vec<Scope>,
}

impl BorrowChecker {
    pub fn new() -> Self {
        // Start with one "global" scope on the stack.
        Self {
            scopes: vec![Scope::default()],
        }
    }

    /// Called by the compiler when it enters a new lexical scope (e.g., `{`).
    pub fn enter_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    /// called by the compiler when it leaves a lexical scope (e.g., `}`).
    /// analyzes the scope that is about to be destroyed 
    /// -- and returns a list of variables that are r to free
    pub fn exit_scope(&mut self) -> Vec<String> {
        let Some(top_scope) = self.scopes.pop() else {
            return vec![];
        };

        let mut variables_to_free = Vec::with_capacity(top_scope.len());
        for (variable_name, info) in top_scope.iter() {
            // obj can be freed if it's still owned by this scope
            // && no references to exist
            if info.state == OwnershipState::Owned && !info.untraceable {
                variables_to_free.push(variable_name.clone());
            }
        }
        variables_to_free
    }

    // You will now add more methods that your compiler's AST walker will call:
    //
    // pub fn declare_owned_variable(&mut self, name: &str) { ... }
    // pub fn move_variable(&mut self, new_name: &str, old_name: &str) { ... }
    // pub fn borrow_variable(&mut self, borrow_name: &str, original_name: &str) { ... }
    // pub fn handle_function_call(&mut self, args: &[&str]) { ... }
}
