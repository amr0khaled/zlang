use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{
    analyzer::scope::{ScopeList, ScopeRes},
    dpanic,
    mir::types::structs::{
        BasicBlock, BinOp, BlockId, Constant, Literal, LocalDecl, LocalId, Operand, Rvalue,
        Statement, Ty, UnOp,
    },
    parser::{
        node::{BoundVar, Node, SymbolRef},
        ops::Operator,
    },
};

pub struct Fun<'a> {
    name: Option<String>,
    pub body: BodyBuilder<'a>,
}

impl<'a> Fun<'a> {
    pub fn new(name: Option<String>) -> Self {
        Self {
            name,
            body: BodyBuilder::new(),
        }
    }
    pub fn new_args(
        name: Option<String>,
        compile_args: &Vec<BoundVar>,
        runtime_args: &Vec<BoundVar>,
    ) -> Self {
        let body = BodyBuilder::new_args(compile_args, runtime_args);
        Self { name, body }
    }
}

pub struct BodyBuilder<'a> {
    sym_table: HashMap<SymbolRef, LocalId>,
    locals: Vec<LocalDecl>,
    blocks: Vec<BasicBlock>,
    scopeslist: Option<Rc<RefCell<ScopeList<'a>>>>,
    current: BlockId,
}

impl<'a> BodyBuilder<'a> {
    pub fn new() -> Self {
        Self {
            sym_table: HashMap::new(),
            locals: vec![],
            blocks: vec![],
            current: 0,
            scopeslist: None,
        }
    }
    pub fn new_args(compile_args: &Vec<BoundVar>, runtime_args: &Vec<BoundVar>) -> Self {
        let mut s = Self::new();
        if compile_args.len() > 0 {
            for arg in compile_args {
                let sym = arg.r.unwrap();
                let ty = Ty::from_dt(arg.ty.expect("WHY DT IS NOT DETERMINED"));
                s.get_ty(&sym);
                s.bind(sym, ty, Some(arg.ident.to_string()));
            }
        }
        if runtime_args.len() > 0 {
            for arg in runtime_args {
                let sym = arg.r.unwrap();
                let ty = Ty::from_dt(arg.ty.expect("WHY DT ISNOT DETERMINED"));
                s.get_ty(&sym);
                s.bind(sym, ty, Some(arg.ident.to_string()));
            }
        }
        s
    }
    pub fn build(&mut self, node: &mut Box<Node<'a>>, scopelist: Rc<RefCell<ScopeList<'a>>>) {
        self.scopeslist = Some(scopelist);
    }
    pub fn eval(&mut self, node: &mut Box<Node<'a>>) {
        match &**node {
            Node::ReturnExpr { node, info } => todo!(),
            Node::IntLit { v, size, ty, info } => todo!(),
            Node::FloatLit { v, size, ty, info } => todo!(),
            Node::BooleanLit { v, info } => todo!(),
            Node::IdentExpr { name, r, ty, info } => todo!(),
            Node::UnaryExpr {
                op,
                node,
                kind,
                ty,
                info,
            } => todo!(),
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
                compile_args,
                runtime_args,
                kind,
                info,
                r,
            } => todo!(),
            //
            Node::FunctionDecl {
                decl,
                compile_params,
                runtime_params,
                block,
                kind,
                info,
            } => todo!(),
            Node::LetDecl {
                decl,
                value,
                kind,
                info,
            } => todo!(),
            Node::AssignStmt {
                ident,
                op,
                value,
                info,
                r,
            } => todo!(),
            Node::ConstDecl {
                decl,
                value,
                kind,
                info,
            } => todo!(),
            Node::Block {
                statements,
                kind,
                info,
                depth,
                is_body,
            } => todo!(),
            //
            Node::Empty => todo!(),
            Node::Dynamic => todo!(),
            Node::DataType(data_type) => todo!(),
            Node::Program { statements, kind } => todo!(),
        }
    }
    pub fn handle_statement(&mut self) {}
    pub fn handle_expr(&mut self) {}
    pub fn handle_var_decl(&mut self, node: &Node<'a>) {
        match node {
            Node::FunctionDecl {
                decl,
                compile_params,
                runtime_params,
                block,
                ..
            } => {}
            Node::LetDecl { decl, value, .. } | Node::ConstDecl { decl, value, .. } => {
                let sym = decl
                    .r
                    .expect("Unexpected error. how does the variable is not referenced yet?");
                let ty = self.get_ty(&sym);
                self.bind(sym, ty, None);
            }
            _ => dpanic!("Unexpected var decl."),
        }
    }
    pub fn expr(&self, node: &Node<'a>) -> Rvalue {
        match node {
            Node::UnaryExpr { op, node, .. } => {
                Rvalue::UnaryOp(UnOp::from_op(*op), self.operand(node))
            }
            Node::BinaryExpr {
                op, left, right, ..
            } => Rvalue::BinaryOp(BinOp::from_op(*op), self.operand(left), self.operand(right)),
            _ => dpanic!("Unexpected oper"),
        }
    }
    pub fn operand(&self, node: &Node<'a>) -> Operand {
        match node {
            Node::IntLit { .. } | Node::FloatLit { .. } | Node::BooleanLit { .. } => {
                Operand::Const(self.lit(node))
            }
            // TODO: See in which use cases Ref is used instead of Copy
            Node::IdentExpr { r, .. } => Operand::Copy(self.local_of(r.unwrap())),
            _ => dpanic!("Unexpected error operand"),
        }
    }
    pub fn rvalue(&self, node: &Node<'a>) -> Rvalue {
        match node {
            Node::IdentExpr { .. } => Rvalue::Use(self.operand(node)),
            Node::UnaryExpr { .. } | Node::BinaryExpr { .. } => self.expr(node),
            _ => dpanic!("Unexpected error rvalue."),
        }
    }
    pub fn assign(&mut self, node: &Node<'a>) -> Statement {
        match node {
            Node::AssignStmt {
                ident,
                op,
                value,
                r,
                ..
            } => {
                if *op == Operator::AssignNew {
                    let sym = r.unwrap();
                    let ty = self.get_ty(&sym);
                    let local = self.bind(sym, ty, None);
                    let v = self.expr(value);
                    return Statement::Assign(Operand::Ref(local), v);
                }
                let _op = BinOp::from_assign(*op);
                let rv = Rvalue::BinaryOp(_op, self.operand(ident), self.operand(node));
                Statement::Assign(self.operand(ident), rv)
            }
            _ => dpanic!("Unexpected error assign."),
        }
    }
    pub fn lit(&self, node: &Node<'a>) -> Constant {
        let (value, ty) = match node {
            Node::IntLit { v, ty, .. } => (Literal::Int(*v), Ty::from_dt(*ty)),
            Node::FloatLit { v, ty, .. } => (Literal::Float(*v), Ty::from_dt(*ty)),
            Node::BooleanLit { v, .. } => (Literal::Bool(*v), Ty::Boolean),
            _ => dpanic!("Unexpected error lit. What happend"),
        };
        Constant { value, ty }
    }
    pub fn lookup(&mut self, id: u32) -> (SymbolRef, Ty) {
        let _scopes = self.scopeslist.as_mut().expect("Scopeslist is not stored");
        let mut scopes = _scopes.borrow_mut();
        match scopes.get().lookup(&id) {
            Some(ScopeRes::Outer(c)) | Some(ScopeRes::Local(c)) => {
                let sym = c.borrow();
                let ty = Ty::from_st(sym.get_type().as_ref().unwrap().clone());
                let _ref = SymbolRef::new(sym.get_id(), sym.depth());
                (_ref, ty)
            }
            None => dpanic!("Unexpected error. variable is not found"),
        }
    }
    pub fn bind(&mut self, sym: SymbolRef, ty: Ty, name: Option<String>) -> LocalId {
        let local = self.locals.len() as LocalId;
        self.locals.push(LocalDecl { name, ty });
        self.sym_table.insert(sym, local);
        local
    }
    pub fn local_of(&self, sym: SymbolRef) -> LocalId {
        *self.sym_table.get(&sym).expect("Unresolved symbol")
    }
    pub fn get_ty(&mut self, sym: &SymbolRef) -> Ty {
        let mut _scopes = self.scopeslist.as_mut().expect("Scopeslist is not stored");
        let mut scopes = _scopes.borrow_mut();
        match scopes.get().lookup(&sym.id) {
            Some(ScopeRes::Outer(r)) | Some(ScopeRes::Local(r)) => {
                let op_ty = r.borrow().get_type().clone();
                let ty = op_ty.expect("How does not have a type until now?");
                Ty::from_st(ty)
            }
            None => dpanic!(
                "Unexpected error get_ty. should the symbol be stored to resolve the data type"
            ),
        }
    }
}
