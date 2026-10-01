use std::collections::HashMap;

use crate::mir::types::{
    block::Block,
    decls::{Globals, LocalDecl},
    dtypes::DataType,
    ins::Operand,
};

pub enum Branch {
    Goto {
        target: u32,
    },
    If {
        cond: Operand,
        then: u32,
        otherwise: u32,
    },
    Return {
        v: Option<Operand>,
    },
    Switch {
        pattern: Operand,
        cases: Vec<u32>,
    },
    Unreachable,
}

pub struct Function<'name> {
    name: &'name str,
    return_type: DataType,
    entry: Block,
    blocks: Vec<Block>,
    terminator: Block,
    vars: Vec<LocalDecl>,
}

impl<'name> Function<'name> {
    pub fn new(name: &'name str, return_type: DataType) -> Self {
        Self {
            name,
            return_type,
            entry: Block::new(),
            blocks: vec![],
            terminator: Block::new(),
            vars: vec![],
        }
    }
    pub fn add_var(&mut self, mut var: LocalDecl) {
        let id = self.vars.len() as u32;
        var.set_id(id);
        self.vars.push(var);
    }
    pub fn add_block(&mut self, mut block: Block) {
        let id = self.blocks.len() as u32;
        block.set_id(id);
        self.blocks.push(block);
    }
}
pub type Functions<'name> = HashMap<&'name str, Function<'name>>;

pub struct Module<'mod_name, 'name> {
    name: &'mod_name str,
    pub funcs: Functions<'name>,
    pub globals: Vec<Globals>,
    entry: bool,
}

impl<'mod_name, 'name> Module<'mod_name, 'name> {
    pub fn new(name: &'mod_name str) -> Self {
        Self {
            name,
            funcs: HashMap::new(),
            globals: vec![],
            entry: false,
        }
    }
    pub fn entry(name: &'mod_name str) -> Self {
        Self {
            name,
            funcs: HashMap::new(),
            globals: vec![],
            entry: true,
        }
    }
    pub fn len_globals(&self) -> usize {
        self.globals.len()
    }
}
