use std::{cell::RefCell, mem, rc::Rc};

use crate::{
    analyzer::{
        gen_ident_id,
        symbol::{Symbol, SymbolTable, SymbolType},
    },
    parser::node::SymbolRef,
};
#[derive(Debug)]
pub struct Scope {
    node: Rc<RefCell<SymbolTable>>,
    parent: Option<Box<Scope>>,
}
#[derive(Debug)]
pub enum ScopeRes {
    Local(Rc<RefCell<Symbol>>),
    Outer(Rc<RefCell<Symbol>>),
}

impl Scope {
    pub fn base(node: Rc<RefCell<SymbolTable>>) -> Self {
        Self { node, parent: None }
    }
    #[allow(dead_code)]
    pub fn new(node: Rc<RefCell<SymbolTable>>, parent: Box<Scope>) -> Self {
        Self {
            node,
            parent: Some(parent),
        }
    }
    pub fn set_parent(&mut self, parent: Box<Scope>) {
        self.parent = Some(parent);
    }
    pub fn get(&self) -> Rc<RefCell<SymbolTable>> {
        self.node.clone()
    }
    pub fn lookup(&mut self, id: &u32) -> Option<ScopeRes> {
        let table = self.node.borrow();
        if let Some(symbol) = table.get(&id) {
            return Some(ScopeRes::Local(symbol.clone()));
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
}

impl ScopeList {
    pub fn new(global: Box<Scope>) -> Self {
        Self {
            head: global,
            depths: vec![0],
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
                ty.unwrap_or_else(|| panic!("Constant shall explicity have type")),
                depth,
            );
        } else {
            sym = Symbol::new(name, ty, depth);
        }
        self.get()
            .get()
            .borrow_mut()
            .insert(id, Rc::new(RefCell::new(sym)));

        SymbolRef::new(id, depth)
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
