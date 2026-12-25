use std::{
    collections::HashMap,
    fmt::Debug,
    sync::{Arc, Mutex},
};

use crate::{
    analyzer::symbol::{self, SymbolStore},
    lexer::types::TokenType,
    mir::types::{
        body::Fun,
        structs::{FnId, FnSig},
    },
    parser::{
        dt::DataType,
        error::Range,
        node::{BoundVar, Ident, Node, NodeDetails, SymbolRef},
    },
};

pub mod types;

/*
fn max(_1: i32, _2: i32) -> i32 {
    let _0: i32;     // return place
    let _3: i32;     // `result`
    let _4: bool;    // temporary for `b > a`

    bb0: {
        _3 = _1;
        _4 = Gt(_2, _1);
        switchInt(_4) -> [0: bb2, otherwise: bb1];
    }
    bb1: {
        _3 = _2;
        goto -> bb2;
    }
    bb2: {
        _0 = _3;
        return;
    }
}
 */
pub struct Mir {
    fns_id: HashMap<SymbolRef, FnId>,
    fns_sig: Vec<FnSig>,
    pub fns: Vec<Fun>,
    order: Vec<String>,
}

impl<'a> Mir {
    pub fn new() -> Self {
        Self {
            fns: vec![],
            fns_id: HashMap::new(),
            fns_sig: vec![],
            order: vec![],
        }
    }
    pub fn eval_fun(&mut self, flat: &mut HashMap<String, Node>, node: &Box<Node>) {
        match &**node {
            Node::FunctionDecl { decl, block, .. } => {
                let name = decl.ident.to_string();
                if !flat.contains_key(&name) {
                    self.order.push(name.clone());
                }
                flat.insert(name, (**node).clone());
                self.eval_fun(flat, block);
            }
            Node::Block { statements, .. } => {
                for s in statements.iter() {
                    self.eval_fun(flat, s)
                }
            }
            _ => {}
        };
    }
    pub fn flatten_fns(&mut self, node: &mut Box<Node>) -> HashMap<String, Node> {
        let mut flat = HashMap::new();
        let mut global_exprs = vec![];
        if let Node::Program { statements, .. } = &mut **node {
            for n in statements.iter() {
                match &**n {
                    Node::FunctionDecl { decl, block, .. } => {
                        let name = String::from(decl.ident.as_str());
                        // dprintln!("name {}", name);
                        if !flat.contains_key(&name) {
                            self.order.push(name.clone());
                        }
                        flat.insert(name.clone(), (**n).clone());
                        self.eval_fun(&mut flat, block);
                    }
                    Node::Block { statements, .. } => global_exprs.extend((*statements).clone()),
                    _ => global_exprs.push((*n).clone()),
                }
            }
        }
        // dprintln!("FN: {:?}", flat.keys());
        if global_exprs.len() > 0 {
            let mut decl = BoundVar::new(
                "__global",
                Some(DataType::Void),
                NodeDetails::new(Range::empty(), TokenType::Function, Ident::new("").as_ptr()),
            );
            decl.r = Some(SymbolRef { id: 0, depth: 0 });
            let global_fun = Node::FunctionDecl {
                decl,
                params: vec![],
                block: Box::new(Node::Block {
                    statements: global_exprs,
                    kind: "",
                    info: NodeDetails::new(
                        Range::empty(),
                        TokenType::OpenBracket,
                        Ident::new("").as_ptr(),
                    ),
                    depth: None,
                    is_body: true,
                }),
                kind: "",
                info: NodeDetails::new(
                    Range::empty(),
                    TokenType::Function,
                    Ident::new("").as_ptr(),
                ),
            };
            let name = String::from("__global");
            self.order.push(name.clone());
            flat.insert(name, global_fun);
        }
        flat
    }
    pub fn build(&mut self, node: &mut Box<Node>, tables: SymbolStore<symbol::Key, symbol::Value>) {
        let mutual_tables = Arc::new(Mutex::new(tables));
        let mut fns;
        {
            fns = self.flatten_fns(node)
        };
        // dprintln!("Funs: {:#?} {}", self.order, fns.len());
        let mut _funs: Vec<Fun> = vec![];
        for k in self.order.iter() {
            if let Some(fun) = fns.remove(k) {
                let mut _fun: Fun;
                if let Node::FunctionDecl {
                    params,
                    block,
                    decl,
                    ..
                } = fun
                {
                    if params.len() <= 0 {
                        _fun = Fun::new(&decl, block, Arc::clone(&mutual_tables));
                    } else {
                        _fun = Fun::new_args(&decl, &params, block, Arc::clone(&mutual_tables));
                    }
                    // signatures.borrow_mut().push(_fun.sig.clone());
                    self.fns_sig.push(_fun.sig.clone());
                    let id = self.fns_sig.len() - 1;
                    self.fns_id.insert(decl.r.unwrap(), id);
                    _funs.push(_fun);
                }
            }
        }
        // dprintln!("fns: {:#?}", self.fns_id);
        for _fn in _funs.iter_mut() {
            _fn.build(self.fns_id.clone(), self.fns_sig.clone());
        }
        self.fns = _funs;
    }
}

impl<'a> Debug for Mir {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for _fn in &self.fns {
            writeln!(f, "{:#?}", _fn)?
        }
        Ok(())
    }
}
