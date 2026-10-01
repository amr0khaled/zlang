use crate::{
    analyzer::symbol::SymbolTable,
    mir::types::{
        control::{Function, Module},
        dtypes::Literal,
        ins::{Op, Operand},
    },
    parser::node::Node,
};

mod block;
mod control;
pub mod decls;
mod dtypes;
mod ins;

pub struct MirBuilder<'node, 'fn_name, 'decl> {
    root: &'node Box<Node<'decl>>,
    tables: Vec<SymbolTable<'decl>>,
    funcs: Vec<Function<'fn_name>>,
}

impl<'node, 'fn_name, 'decl> MirBuilder<'node, 'fn_name, 'decl> {
    pub fn new(root: &'node Box<Node<'decl>>, tables: Vec<SymbolTable<'decl>>) -> Self {
        Self {
            root,
            tables,
            funcs: vec![],
        }
    }
    pub fn build(&mut self) {}
    // TODO: See if this needs to reutrn Operand or store variables directly
    fn emit(&mut self, node: Box<Node<'node>>) -> Option<Operand> {
        match *node {
            Node::Ref(id, _) => Some(Operand::Ref(id)),
            Node::IntegerLit { v, .. } => Some(Operand::Lit(Literal::I32(v as i32))),
            Node::FloatLit { v, .. } => Some(Operand::Lit(Literal::F32(v as f32))),
            Node::BooleanLit { v, .. } => Some(Operand::Lit(Literal::Boolean(v))),
            Node::Dynamic => None,
            Node::IdentExpr { name, r, ty, info } => {
                let re = r.unwrap();
                self.emit(re)
            }
            // TODO: Determine how to create new variables to temporary move data
            Node::UnaryExpr { op, node, .. } => {
                let ops = Op::from_operator(op);
            }
            Node::BinaryExpr {
                op,
                left,
                right,
                kind,
                ty,
                info,
            } => todo!(),
            Node::CallExpr {
                ident,
                args,
                kind,
                info,
                r,
            } => todo!(),
            Node::VarDeclStmt {
                ident,
                value,
                kind,
                info,
                r,
            } => todo!(),
            Node::AssignStmt {
                ident,
                op,
                value,
                info,
                r,
            } => todo!(),
            Node::ConstDeclStmt {
                ident,
                value,
                kind,
                info,
                r,
            } => todo!(),
            Node::ExprStmt { node, info } => todo!(),
            Node::ReturnExpr { node, info } => todo!(),
            Node::Block {
                statements,
                kind,
                info,
                depth,
                is_body,
            } => todo!(),
            Node::Program { statements, kind } => todo!(),
            Node::Empty => todo!(),
        }
    }
}
