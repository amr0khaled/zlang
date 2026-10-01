use std::collections::HashMap;

use crate::mir::types::ins::Ins;

pub struct Block {
    pub id: u32,
    exprs: Vec<Ins>,
}

impl Block {
    fn raw(id: u32, exprs: Vec<Ins>) -> Self {
        Self { id, exprs }
    }

    pub fn new() -> Self {
        Self {
            id: 0,
            exprs: vec![],
        }
    }
    pub fn from(exprs: Vec<Ins>) -> Self {
        Self { id: 0, exprs }
    }
    pub fn set_id(&mut self, id: u32) {
        self.id = id
    }
}

pub type Blocks = HashMap<u32, Block>;
