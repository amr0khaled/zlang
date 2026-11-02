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

pub struct MirBuilder<'node, 'decl, 'f> {
    root: &'node Box<Node<'decl>>,
    tables: Vec<SymbolTable<'decl>>,
    funcs: Vec<Fun<'f>>,
    blocks: Vec<Node<'decl>>,
    fun_tables: HashMap<FnId, BlockId>,
}

impl<'node, 'decl, 'f> MirBuilder<'node, 'decl, 'f> {
    pub fn new(root: &'node Box<Node<'decl>>, tables: Vec<SymbolTable<'decl>>) -> Self {
        Self {
            root,
            tables,
            funcs: vec![],
            blocks: vec![],
            fun_tables: HashMap::new(),
        }
    }
    pub fn flatten(&mut self, node: &mut Box<Node<'decl>>) {
        match &mut *(*node) {
            Node::FunctionDecl {
                decl,
                compile_params,
                runtime_params,
                block,
                ..
            } => {
                let fun =
                    Fun::new_args(Some(decl.ident.to_string()), compile_params, runtime_params);
                self.funcs.push(fun);
                self.blocks.push((&**block).clone());
                let fn_id = self.funcs.len() as FnId;
                let block_id = self.blocks.len() as BlockId;
                self.fun_tables.insert(fn_id, block_id);
            }
            Node::Block { statements, .. } | Node::Program { statements, .. } => {
                for stmt in statements {
                    self.flatten(stmt);
                }
            }
            _ => {}
        }
    }
    pub fn build(&mut self) {}
    // TODO: See if this needs to reutrn Operand or store variables directly
    fn emit(&mut self, node: Box<Node<'node>>) -> Option<Operand> {
        match *node {
            Node::Dynamic => None,
            _ => dpanic!("SSS"),
        }
    }
}
