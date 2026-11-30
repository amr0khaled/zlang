use std::{
    cell::{Ref, RefCell},
    collections::HashMap,
    fmt::Debug,
    hash::Hash,
    rc::Rc,
};

use crate::{
    analyzer::{scope::ScopeList, symbol::SymbolTable},
    dprintln,
    lexer::types::TokenType,
    mir::types::{
        body::Fun,
        structs::{Constant, FnId, FnSig, Literal::Bool, Rvalue::UnaryOp, Ty},
    },
    parser::node::{BoundVar, DataType, Node, NodeDetails, SymbolRef},
};

mod types;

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
pub struct Mir<'a> {
    fns_id: HashMap<SymbolRef, FnId>,
    fns_sig: Vec<FnSig>,
    pub fns: Vec<Fun<'a>>,
}

impl<'a> Mir<'a> {
    pub fn new() -> Self {
        Self {
            fns: vec![],
            fns_id: HashMap::new(),
            fns_sig: vec![],
        }
    }
    pub fn eval_fun(
        &mut self,
        parent: Option<String>,
        flat: &mut HashMap<String, Node<'a>>,
        node: &Box<Node<'a>>,
    ) {
        match &**node {
            Node::FunctionDecl { decl, block, .. } => {
                let parent_name = if parent.is_some() {
                    let mut name = parent.unwrap().clone();
                    name.push_str("::");
                    name
                } else {
                    String::new()
                };
                let mut name = parent_name.clone();
                name.push_str(decl.ident);
                flat.insert(name.clone(), *node.clone());
                self.eval_fun(Some(name), flat, block);
            }
            Node::Block { statements, .. } => {
                for s in statements {
                    self.eval_fun(parent.clone(), flat, s)
                }
            }
            _ => {}
        };
    }
    pub fn flatten_fns(&mut self, node: &Box<Node<'a>>) -> HashMap<String, Node<'a>> {
        let mut flat = HashMap::new();
        let mut global_exprs = vec![];
        if let Node::Program { statements, .. } = &**node {
            for n in statements {
                match &**n {
                    Node::FunctionDecl { decl, block, .. } => {
                        let name = String::from(decl.ident);
                        flat.insert(name.clone(), *n.clone());
                        self.eval_fun(Some(name), &mut flat, block);
                    }
                    Node::Block { statements, .. } => global_exprs.extend((*statements).clone()),
                    _ => global_exprs.push((*n).clone()),
                }
            }
        }
        if global_exprs.len() > 0 {
            let mut decl = BoundVar::new(
                "__global",
                Some(DataType::Void),
                NodeDetails::new(0, 0, TokenType::Function),
            );
            decl.r = Some(SymbolRef { id: 0, depth: 0 });
            let global_fun = Node::FunctionDecl {
                decl,
                compile_params: vec![],
                runtime_params: vec![],
                block: Box::new(Node::Block {
                    statements: global_exprs,
                    kind: "",
                    info: NodeDetails::new(0, 0, TokenType::OpenBracket),
                    depth: None,
                    is_body: true,
                }),
                kind: "",
                info: NodeDetails::new(0, 0, TokenType::Function),
            };
            flat.insert(String::from("__global"), global_fun);
        }
        flat
    }
    pub fn build(&mut self, node: &mut Box<Node<'a>>, tables: Vec<Rc<RefCell<SymbolTable<'a>>>>) {
        let mutual_tables = Rc::new(RefCell::new(tables));
        let fns;
        {
            fns = self.flatten_fns(node)
        };
        dprintln!("Funs: {:#?}", fns.keys());
        let mut _funs: Vec<Fun<'_>> = vec![];
        for (name, fun) in fns {
            let mut _fun: Fun<'a>;
            dprintln!("FUNSSSS; {:#?}", fun);
            if let Node::FunctionDecl {
                compile_params,
                runtime_params,
                block,
                decl,
                ..
            } = fun
            {
                if compile_params.len() <= 0 && runtime_params.len() <= 0 {
                    _fun = Fun::new(&decl, block, Rc::clone(&mutual_tables));
                } else {
                    _fun = Fun::new_args(
                        &decl,
                        &compile_params,
                        &runtime_params,
                        block,
                        Rc::clone(&mutual_tables),
                    );
                }
                // signatures.borrow_mut().push(_fun.sig.clone());
                self.fns_sig.push(_fun.sig.clone());
                let id = self.fns_sig.len() - 1;
                self.fns_id.insert(decl.r.unwrap(), id);
                _funs.push(_fun);
            }
        }
        for _fn in _funs.iter_mut() {
            _fn.body.build(self.fns_id.clone(), self.fns_sig.clone());
        }
        self.fns = _funs;
    }
}

impl<'a> Debug for Mir<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for _fn in &self.fns {
            writeln!(f, "{:#?}", _fn)?
        }
        Ok(())
    }
}
