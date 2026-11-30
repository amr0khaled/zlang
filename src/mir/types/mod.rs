use std::collections::HashMap;

use crate::{
    analyzer::symbol::SymbolTable,
    dpanic,
    mir::types::{
        body::Fun,
        structs::{BlockId, FnId, Operand, Ty},
    },
    parser::node::Node,
};

// mod block;
pub mod body;
pub mod structs;
