use std::{
    cell::{Ref, RefCell},
    collections::HashMap,
    fmt::Debug,
    mem::MaybeUninit,
    rc::Rc,
};

use crate::{
    analyzer::{
        scope::{ScopeList, ScopeRes},
        symbol::{Symbol, SymbolTable, SymbolType},
    },
    dpanic, dprintln,
    mir::types::structs::{
        BasicBlock, BinOp, BlockId, Constant, FnId, FnSig, Literal, LocalDecl, LocalId, Operand,
        Rvalue, Statement, Terminator, Ty, UnOp,
    },
    parser::{
        node::{BoundVar, DataType, Node, SymbolRef},
        ops::Operator,
    },
};

pub struct Fun<'a> {
    name: Option<String>,
    pub body: BodyBuilder<'a>,
    pub sig: FnSig,
}

impl<'a> Fun<'a> {
    pub fn new(
        decl: &BoundVar,
        block: Box<Node<'a>>,
        tables: Rc<RefCell<Vec<Rc<RefCell<SymbolTable<'a>>>>>>,
    ) -> Self {
        dprintln!("Fun: {:?}", decl.ident);
        let (body, sig) = BodyBuilder::new(block, tables, decl.ty);
        Self {
            name: Some(decl.ident.to_string()),
            body,
            sig,
        }
    }
    pub fn new_args(
        decl: &BoundVar,
        compile_args: &Vec<BoundVar>,
        runtime_args: &Vec<BoundVar>,
        block: Box<Node<'a>>,
        tables: Rc<RefCell<Vec<Rc<RefCell<SymbolTable<'a>>>>>>,
    ) -> Self {
        let (body, sig) = BodyBuilder::new_args(block, tables, compile_args, runtime_args, decl.ty);
        dprintln!("Fun: {:?}", decl.ident);
        Self {
            name: Some(decl.ident.to_string()),
            body,
            sig,
        }
    }
}
impl<'a> Debug for Fun<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fn {}", self.name.clone().unwrap(),)?;
        if self.sig.ret_ty.is_some() && self.sig.ret_ty.clone().unwrap() != Ty::Void {
            write!(f, ": {:?}", self.sig.ret_ty.clone().unwrap())?;
        }
        write!(f, "{:?}", self.sig.compile_params)?;
        write!(f, "(")?;
        let it = self.sig.runtime_params.iter();
        let len = it.len();
        for (i, param) in it.enumerate() {
            if i == len - 1 {
                write!(f, "{:?}", param)?;
            } else {
                write!(f, "{:?}, ", param)?;
            }
        }
        write!(f, ")")?;
        writeln!(f, " {:#?}", self.body)
    }
}

pub struct BodyBuilder<'a> {
    sym_table: HashMap<SymbolRef, LocalId>,
    locals: Vec<LocalDecl>,
    blocks: Vec<BasicBlock>,
    terminator: BlockId,
    tables: Rc<RefCell<Vec<Rc<RefCell<SymbolTable<'a>>>>>>,
    current: BlockId,
    block: Box<Node<'a>>,
    sigs: Option<Vec<FnSig>>,
    fns: Option<HashMap<SymbolRef, FnId>>,
}

impl<'a> BodyBuilder<'a> {
    pub fn new(
        block: Box<Node<'a>>,
        tables: Rc<RefCell<Vec<Rc<RefCell<SymbolTable<'a>>>>>>,
        dt: Option<DataType>,
    ) -> (Self, FnSig) {
        (
            Self {
                sym_table: HashMap::new(),
                locals: vec![],
                blocks: vec![],
                terminator: 0,
                current: 0,
                tables,
                block,
                sigs: None,
                fns: None,
            },
            FnSig::new(
                &vec![],
                &vec![],
                if dt.is_some() {
                    Some(Ty::from_dt(dt.unwrap()))
                } else {
                    Some(Ty::Void)
                },
            ),
        )
    }
    pub fn new_args(
        block: Box<Node<'a>>,
        tables: Rc<RefCell<Vec<Rc<RefCell<SymbolTable<'a>>>>>>,
        compile_args: &Vec<BoundVar>,
        runtime_args: &Vec<BoundVar>,
        dt: Option<DataType>,
    ) -> (Self, FnSig) {
        let (mut s, _) = Self::new(block, tables, dt);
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
                dprintln!("{:?}, ", arg);
                let sym = arg.r.unwrap();
                let ty = Ty::from_dt(arg.ty.expect("WHY DT ISNOT DETERMINED"));
                s.get_ty(&sym);
                s.bind(sym, ty, Some(arg.ident.to_string()));
            }
        }
        (
            s,
            FnSig::new(
                compile_args,
                runtime_args,
                if dt.is_some() {
                    Some(Ty::from_dt(dt.unwrap()))
                } else {
                    Some(Ty::Void)
                },
            ),
        )
    }
    pub fn build(&mut self, funs: HashMap<SymbolRef, FnId>, sigs: Vec<FnSig>) {
        self.sigs = Some(sigs);
        self.fns = Some(funs);
        self.blocks.push(BasicBlock::new(None, self.blocks.len()));
        let mut node = self.block.clone();
        {
            // dprintln!("Root node: {:#?}", node);
            self.eval(&mut node);
        }
    }
    fn eval(&mut self, node: &mut Box<Node<'a>>) -> Option<Rvalue> {
        dprintln!("eval {:#?}", node);
        let v = match &mut **node {
            Node::ReturnExpr { node, .. } => {
                let rv_op = self.eval(node);
                // If there a value determine the type and store it, if not then void is returned
                let tmp = if rv_op.is_some() {
                    let rv = match rv_op {
                        Some(e) => e,
                        None => dpanic!("How did this happen?: {:#?}", rv_op),
                    };
                    let ty = self.get_ty_from_rvalue(&rv);
                    let tmp = self.new_tmp(ty);
                    dprintln!("FF {:?}", rv.clone());
                    let stmt = Statement::Assign(Operand::Ref(tmp), rv);
                    self.get_block().stmts.push(stmt);
                    Some(tmp)
                } else {
                    None
                };
                // Define Goto instruction
                let id = self.blocks.len();
                self.get_block().terminator = Some(Terminator::Goto { target: id });

                // Define return block
                let block = BasicBlock::new(Some(Terminator::Return { target: tmp }), id);
                self.terminator = id;
                self.blocks.push(block);
                // Switch block to return block
                self.next_block();
                if tmp.is_some() {
                    Some(Rvalue::Use(Operand::Copy(tmp.unwrap())))
                } else {
                    None
                }
            }
            Node::IdentExpr { .. }
            | Node::IntLit { .. }
            | Node::FloatLit { .. }
            | Node::BooleanLit { .. }
            | Node::UnaryExpr { .. }
            | Node::BinaryExpr { .. }
            | Node::CallExpr { .. } => Some(self.eval_rhs(node)),
            //
            Node::FunctionDecl {
                decl,
                compile_params,
                runtime_params,
                ..
            } => {
                // let mut _compile_params = vec![];
                // let mut _runtime_params = vec![];
                // for arg in compile_params {
                //     let dt = if arg.ty.is_none() {DataType::Void} else {
                //         arg.ty.unwrap()
                //     };
                //     _compile_params.push(Ty::from_dt(dt));
                // }
                // for arg in runtime_params {
                //     let dt = if arg.ty.is_none() {DataType::Void} else {
                //         arg.ty.unwrap()
                //     };
                //     _runtime_params.push(Ty::from_dt(dt));
                // }
                // let ty = if decl.ty.is_none() {None} else {
                //     Some(Ty::from_dt(decl.ty.unwrap()))
                // };
                // let sig = FnSig::new(_compile_params, _runtime_params, ty);
                // self.sym_table
                None
            }
            Node::LetDecl { .. } | Node::ConstDecl { .. } => self.eval_decl(node),
            Node::AssignStmt { op, value, r, .. } => {
                if *op == Operator::AssignNew {
                    self.eval_decl(node);
                    return None;
                }
                if let Some(re) = r {
                    let v = self.eval(value);
                    if v.is_none() {
                        dpanic!("Value as NONE !!!!")
                    }
                    let id_op = self.sym_table.get(re);
                    if let Some(id) = id_op {
                        let local_ref = Operand::Ref(*id);
                        let stmt = Statement::Assign(local_ref.clone(), v?);
                        self.get_block().stmts.push(stmt);
                        return Some(Rvalue::Use(local_ref));
                    }
                }
                dpanic!("That is weird in assign operators")
            }
            Node::Block { statements, .. } => {
                let mut last = None;
                for stmt in statements.iter_mut() {
                    // dprintln!("Current node in block statements: {:#?}", stmt);
                    if let Node::ReturnExpr { .. } = &**stmt {
                        // dprintln!("RETURN {:#?}", stmt);
                        last = self.eval(stmt);
                        // dprintln!("LAST: {:#?}", last);
                    } else {
                        self.eval(stmt);
                    }
                }
                last
            }
            //
            Node::Empty => None,
            Node::Dynamic => None,
            Node::DataType(..) => dpanic!("This DataType shouldn't happen"),
            Node::Program { .. } => todo!("This Program shouldn't happen"),
        };
        dprintln!("v {:#?}", v);
        v
    }
    pub fn eval_decl(&mut self, node: &mut Box<Node<'a>>) -> Option<Rvalue> {
        match &mut **node {
            Node::LetDecl { decl, value, .. } | Node::ConstDecl { decl, value, .. } => {
                let sym = decl
                    .r
                    .expect("Unexpected error. how does the variable is not referenced yet?");
                dprintln!("decl: {:#?}", decl);
                let ty = self.get_ty(&sym);
                let name = if decl.ident.is_empty() {
                    None
                } else {
                    Some(String::from(decl.ident))
                };
                let id = self.bind(sym, ty, name);
                let v = self.eval(value);
                if v.is_none() {
                    dpanic!("Value as NONE !!!! {:#?}", value)
                }
                dprintln!("VV {:?}:", v);
                let stmt = Statement::Assign(Operand::Ref(id), v?);
                self.get_block().stmts.push(stmt);
            }
            Node::AssignStmt {
                ident, value, r, ..
            } => {
                if let Node::IdentExpr { name, .. } = &**ident {
                    let sym =
                        r.expect("Unexpected error. how does the variable is not referenced yet?");
                    let ty = self.get_ty(&sym);
                    let _name = if name.is_empty() {
                        None
                    } else {
                        Some(String::from(*name))
                    };
                    let id = self.bind(sym, ty, _name);
                    let v = self.eval_rhs(value);
                    dprintln!("VV {:?}:", v);
                    let stmt = Statement::Assign(Operand::Ref(id), v);
                    self.get_block().stmts.push(stmt);
                }
            }
            _ => dpanic!("Shouldn't exist Decl"),
        }
        None
    }
    fn eval_rvalue(&mut self, rv: Rvalue) -> Rvalue {
        match rv {
            Rvalue::Use(..) => rv.clone(),
            Rvalue::BinaryOp(.., ref operand) | Rvalue::UnaryOp(.., ref operand) => {
                let ty = self.get_ty_from_operand(&operand);
                let tmp = self.new_tmp(ty);
                let _ref = Operand::Ref(tmp);
                dprintln!("DDDD {:?}", rv.clone());
                self.get_block()
                    .stmts
                    .push(Statement::Assign(_ref.clone(), rv.clone()));
                Rvalue::Use(_ref)
            }
        }
    }
    pub fn eval_oper(&mut self, node: &mut Box<Node<'a>>) -> Operand {
        match &**node {
            Node::IntLit { .. } | Node::FloatLit { .. } | Node::BooleanLit { .. } => {
                Operand::Const(self.eval_lit(node))
            }
            Node::IdentExpr { r, .. } => {
                let mut id = None;
                if let Some(re) = r {
                    dprintln!("Sym: {:#?}", re);
                    dprintln!("Sym in symtable: {:#?}", self.sym_table.get(re));
                    if let Some(d) = self.sym_table.get(re) {
                        id = Some(d);
                    }
                }
                if id.is_none() {
                    dpanic!("What?????? identifier not stored???: {:#?}", node);
                }
                Operand::Ref(*id.unwrap())
            }
            _ => dpanic!("SSS ERROR"),
        }
    }
    pub fn eval_rhs(&mut self, node: &mut Box<Node<'a>>) -> Rvalue {
        // dprintln!("Node: {:#?}", node);
        match &mut **node {
            Node::IntLit { .. }
            | Node::FloatLit { .. }
            | Node::BooleanLit { .. }
            | Node::IdentExpr { .. } => Rvalue::Use(self.eval_oper(node)),
            Node::UnaryExpr { op, node, .. } => {
                let oper = self.eval_oper(node);
                dprintln!("Op: {:#?} {:#?}", op, oper);
                dprintln!("FW {:?}", oper.clone());
                let v = self.eval_rvalue(Rvalue::UnaryOp(UnOp::from_op(*op), oper));
                v
            }
            Node::BinaryExpr {
                op, left, right, ..
            } => {
                let _left = self.eval_oper(left);
                let _right = self.eval_oper(right);
                self.eval_rvalue(Rvalue::BinaryOp(BinOp::from_op(*op), _left, _right))
            }
            Node::CallExpr {
                ident,
                compile_args,
                runtime_args,
                r,
                ..
            } => {
                if let Node::IdentExpr { name, .. } = &**ident {
                    // dprintln!("R CALL {:#?}", ident);
                    let sym =
                        r.expect("Unexpected error. how does the variable is not referenced yet?");
                    dprintln!("Sym of fun: {:#?}", sym);
                    let ty;
                    {
                        let fn_id = self.fns.as_mut().unwrap().get(&sym);
                        if fn_id.is_none() {
                            dpanic!("Function is not declared??")
                        }
                        let ret_ty = self.sigs.as_mut().unwrap()[*fn_id.unwrap()].clone();
                        ty = Ty::Fn(Box::new(ret_ty));
                    }
                    let return_local = self.new_tmp(ty);
                    let mut _compile_args = vec![];
                    let mut _runtime_args = vec![];
                    for arg in compile_args {
                        _compile_args.push(self.eval_oper(arg));
                    }
                    for arg in runtime_args {
                        _runtime_args.push(self.eval_oper(arg));
                    }
                    let block_id = self.blocks.len();
                    let return_block =
                        BasicBlock::new(Some(Terminator::Goto { target: 0 }), block_id);
                    let terminator = Terminator::Call {
                        fun: String::from(*name),
                        compile_args: _compile_args,
                        runtime_args: _runtime_args,
                        dest: return_local,
                        target: block_id,
                    };
                    self.get_block().terminator = Some(terminator);
                    self.blocks.push(return_block);
                    self.next_block();

                    return Rvalue::Use(Operand::Copy(return_local));
                }
                dpanic!("RR")
            }
            _ => dpanic!("Shouldn't exist RHS"),
        }
    }
    pub fn eval_lit(&mut self, node: &mut Box<Node<'a>>) -> Constant {
        let (lit, ty) = match &**node {
            Node::IntLit { v, ty, .. } => (Literal::Int(*v), Ty::from_dt(*ty)),
            Node::FloatLit { v, ty, .. } => (Literal::Float(*v), Ty::from_dt(*ty)),
            Node::BooleanLit { v, .. } => (Literal::Bool(*v), Ty::Boolean),
            _ => dpanic!("Shouldn't exist Literal"),
        };
        Constant::new(lit, ty)
    }
    fn lookup(&mut self, id: &u32, depth: &usize) -> (SymbolRef, Ty) {
        let tables = self.tables.borrow();
        let table = match tables.get(depth.clone()) {
            Some(table) => table.borrow(),
            None => dpanic!("Unexpected error. This table doesn't exist"),
        };
        let sym = match table.get(&id) {
            Some(s) => s.borrow(),
            None => {
                dpanic!(
                    "Unexpected error. The symbol doesn't exist\nid: {}, depth: {}\nTable: {:#?}",
                    id,
                    depth,
                    tables
                )
            }
        };

        let ty = Ty::from_st(sym.get_type().as_ref().unwrap().clone());
        let _ref = SymbolRef::new(sym.get_id(), sym.depth());
        (_ref, ty)
    }
    fn bind(&mut self, sym: SymbolRef, ty: Ty, name: Option<String>) -> LocalId {
        let local = self.locals.len() as LocalId;
        self.locals.push(LocalDecl {
            name,
            ty,
            index: local,
        });
        self.sym_table.insert(sym, local);
        local
    }
    fn local_of(&self, sym: SymbolRef) -> LocalId {
        *self.sym_table.get(&sym).expect("Unresolved symbol")
    }
    fn get_ty(&mut self, sym: &SymbolRef) -> Ty {
        let (_, ty) = self.lookup(&sym.id, &sym.depth);
        ty
    }
    fn get_ty_from_rvalue(&mut self, rv: &Rvalue) -> Ty {
        match rv {
            Rvalue::Use(operand) => self.get_ty_from_operand(operand),
            Rvalue::BinaryOp(..) | Rvalue::UnaryOp(..) => {
                let _rv = self.eval_rvalue(rv.clone());
                if let Rvalue::Use(ref operand) = _rv {
                    self.get_ty_from_operand(operand)
                } else {
                    Ty::Void
                }
            }
        }
    }
    fn get_ty_from_operand(&mut self, oper: &Operand) -> Ty {
        match oper {
            Operand::Ref(id) | Operand::Copy(id) => self.get_ty_from_local_id(id),
            Operand::Const(constant) => constant.ty.clone(),
        }
    }
    fn get_ty_from_local_id(&mut self, id: &u32) -> Ty {
        self.locals[*id as usize].ty.clone()
    }
    fn get_block(&mut self) -> &mut BasicBlock {
        &mut self.blocks[self.current]
    }
    fn next_block(&mut self) {
        self.current += 1
    }
    fn new_tmp(&mut self, ty: Ty) -> LocalId {
        let local = self.locals.len() as LocalId;
        self.locals.push(LocalDecl {
            name: None,
            ty,
            index: local,
        });
        local
    }
}

impl<'a> Debug for BodyBuilder<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !f.alternate() {
            write!(f, "{{")?;
            for local in &self.locals {
                write!(f, "{:?} ", local)?;
            }
            for (i, block) in self.blocks.iter().enumerate() {
                if i != self.terminator {
                    write!(f, "\n{:?}", block)?
                }
            }
            return write!(f, "{:?}}}", self.blocks[self.terminator]);
        }

        writeln!(f, "{{")?;
        for local in &self.locals {
            for line in format!("{:#?}", local).lines() {
                writeln!(f, "    {line}")?;
            }
        }
        writeln!(f, "")?;
        for (i, block) in self.blocks.iter().enumerate() {
            if i != self.terminator {
                for line in format!("{:#?}", block).lines() {
                    writeln!(f, "    {line}")?;
                }
            }
        }
        for line in format!("{:#?}", self.blocks[self.terminator]).lines() {
            writeln!(f, "    {line}")?;
        }
        write!(f, "}}")
    }
}
