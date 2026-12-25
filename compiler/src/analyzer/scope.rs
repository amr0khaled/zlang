use std::{
    mem,
    sync::{Arc, Mutex},
};

use crate::{
    analyzer::{
        error::SemaError,
        gen_ident_id,
        symbol::{self, Symbol, SymbolTable, SymbolType},
    },
    parser::{error::Range, node::SymbolRef},
};
#[derive(Debug)]
pub struct Scope {
    node: SymbolTable,
    parent: Option<Box<Scope>>,
}
#[derive(Debug)]
pub enum ScopeRes {
    Local(Arc<Mutex<Symbol>>),
    Outer(Arc<Mutex<Symbol>>),
}

impl Scope {
    pub fn base(node: SymbolTable) -> Self {
        Self { node, parent: None }
    }
    #[allow(dead_code)]
    pub fn new(node: SymbolTable, parent: Box<Scope>) -> Self {
        Self {
            node,
            parent: Some(parent),
        }
    }
    pub fn set_parent(&mut self, parent: Box<Scope>) {
        self.parent = Some(parent);
    }
    pub fn get(&self) -> SymbolTable {
        self.node.clone()
    }
    pub fn lookup(&mut self, id: &u32) -> Option<ScopeRes> {
        let table = self.node.lock().unwrap();
        if let Some(symbol) = table.get(&id) {
            return Some(ScopeRes::Local(Arc::clone(symbol)));
        }
        match &mut self.parent {
            Some(parent) => match parent.lookup(&id) {
                None => None,
                Some(ScopeRes::Local(symbol)) | Some(ScopeRes::Outer(symbol)) => {
                    Some(ScopeRes::Outer(symbol))
                }
            },
            None => None,
        }
    }
}
#[derive(Debug)]
pub struct ScopeList {
    head: Box<Scope>,
    depths: Vec<usize>,
    error: Option<SemaError>,
}

impl ScopeList {
    pub fn new(global: Box<Scope>) -> Self {
        Self {
            head: global,
            depths: vec![0],
            error: None,
        }
    }
    pub fn push(&mut self, scope: Box<Scope>, depth: usize) {
        let old_head = mem::replace(&mut self.head, scope);
        self.depths.push(depth);
        self.head.set_parent(old_head);
    }
    pub fn pop(&mut self) -> Option<Box<Scope>> {
        if let Some(parent) = self.head.parent.take() {
            self.depths.pop();
            Some(mem::replace(&mut self.head, parent))
        } else {
            None
        }
    }
    pub fn get(&mut self) -> &mut Box<Scope> {
        &mut self.head
    }
    pub fn declare<'a>(
        &mut self,
        name: &'a str,
        ty: Option<SymbolType>,
        is_const: bool,
    ) -> SymbolRef {
        let id = gen_ident_id(name);
        let sym;
        let depth = { *self.depths.last().unwrap() };
        if is_const {
            sym = Symbol::new_const(
                name,
                ty.unwrap_or_else(|| {
                    self.error = Some(SemaError::new(
                        String::from("Constant shall explicity have type"),
                        Range::empty(),
                        0 as *const u8,
                    ));
                    SymbolType::Uninitialized
                }),
                depth,
            );
        } else {
            sym = Symbol::new(name, ty, depth);
        }
        self.get()
            .get()
            .lock()
            .unwrap()
            .insert(id, Arc::new(Mutex::new(sym)));

        SymbolRef::new(id, depth)
    }
    pub fn get_error(&mut self) -> Option<SemaError> {
        let err = self.error.clone();
        self.error = None;
        err
    }
    #[allow(dead_code)]
    pub fn count_live(&self) -> usize {
        let mut count = 1;
        let mut scope = &self.head;
        loop {
            match &scope.parent {
                Some(parent) => {
                    count += 1;
                    scope = parent;
                }
                None => return count,
            }
        }
    }
}
