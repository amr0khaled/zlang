use std::{
    cell::RefCell,
    collections::HashMap,
    fmt::Debug,
    rc::Rc,
    sync::{Arc, Mutex},
};

use z_common::dpanic;

use crate::{
    analyzer::symbol::{self, Store, SymbolStore, SymbolTable},
    mir::types::structs::{
        BasicBlock,
        BinOp::{self, Add, Sub},
        BlockId, Constant, FnId, FnSig, Literal, LocalDecl, LocalId, Operand, Rvalue, Statement,
        Terminator, Ty, UnOp,
    },
    parser::{
        dt::DataType,
        node::{BoundVar, Node, SymbolRef},
        ops::Operator,
    },
};

#[derive(Clone)]
pub struct Fun {
    pub name: Option<String>,
    pub body: BodyBuilder,
    pub sig: FnSig,
}

impl<'a> Fun {
    pub fn new(
        decl: &BoundVar,
        block: Box<Node>,
        tables: Arc<Mutex<SymbolStore<symbol::Key, symbol::Value>>>,
    ) -> Self {
        // dprintln!("Fun: {:?}", decl.ident);
        let (body, sig) = BodyBuilder::new(block, tables, decl.ty);
        Self {
            name: Some(decl.ident.to_string()),
            body,
            sig,
        }
    }
    pub fn new_args(
        decl: &BoundVar,
        args: &Vec<BoundVar>,
        block: Box<Node>,
        tables: Arc<Mutex<SymbolStore<symbol::Key, symbol::Value>>>,
    ) -> Self {
        let (body, sig) = BodyBuilder::new_args(block, tables, args, decl.ty);
        // dprintln!("Fun: {:?}", decl.ident);
        Self {
            name: Some(decl.ident.to_string()),
            body,
            sig,
        }
    }
    pub fn build(&mut self, funs: HashMap<SymbolRef, FnId>, sigs: Vec<FnSig>) {
        self.body.build(funs, sigs);
        // WARNING: This process isn't needed because _start will call main not __global
        // And __global is only for defining global constants
        if self.name.is_some() && self.name == Some(String::from("__global")) {
            let id = self.body.new_tmp(Ty::Void);
            let block_id = self.body.blocks.len();
            let return_block =
                BasicBlock::new(Some(Terminator::Return { target: Some(id) }), block_id);
            let terminator = Terminator::Call {
                fun: String::from("main"),
                args: vec![],
                dest: id,
                target: block_id,
            };
            self.body.get_block().terminator = Some(terminator);
            self.body.blocks.push(return_block);
            self.body.next_block();
        }
    }
}
impl<'a> Debug for Fun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fn {}", self.name.clone().unwrap(),)?;
        if self.sig.ty.is_some() && self.sig.ty.clone().unwrap() != Ty::Void {
            write!(f, ": {:?}", self.sig.ty.clone().unwrap())?;
        }
        write!(f, "(")?;
        let it = self.sig.params.iter();
        let len = it.len();
        let (params, locals) = self.body.locals.split_at(len);
        for (i, param) in params.iter().enumerate() {
            let name = if self.name.is_none() {
                format_args!("_{}", param.index)
            } else {
                format_args!("_{} debug({})", param.index, param.name.clone().unwrap())
            };
            if i == len - 1 {
                write!(f, "{}: {:?}", name, param.ty)?;
            } else {
                write!(f, "{}: {:?}, ", name, param.ty)?;
            }
        }
        writeln!(f, ") {{")?;
        for local in locals {
            for line in format!("{:#?}", local).lines() {
                writeln!(f, "    {line}")?;
            }
        }
        writeln!(f, "")?;
        write!(f, "{:#?}", self.body)?;
        write!(f, "}}")
    }
}

#[derive(Clone)]
pub struct BodyBuilder {
    sym_table: HashMap<SymbolRef, LocalId>,
    locals: Vec<LocalDecl>,
    blocks: Vec<BasicBlock>,
    terminator: BlockId,
    tables: Arc<Mutex<SymbolStore<symbol::Key, symbol::Value>>>,
    current: BlockId,
    block: Box<Node>,
    sigs: Option<Vec<FnSig>>,
    fns: Option<HashMap<SymbolRef, FnId>>,
}

impl<'a> BodyBuilder {
    pub fn new(
        block: Box<Node>,
        tables: Arc<Mutex<SymbolStore<symbol::Key, symbol::Value>>>,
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
                if dt.is_some() {
                    Some(Ty::from_dt(dt.unwrap()))
                } else {
                    Some(Ty::Void)
                },
            ),
        )
    }
    pub fn new_args(
        block: Box<Node>,
        tables: Arc<Mutex<SymbolStore<symbol::Key, symbol::Value>>>,
        args: &Vec<BoundVar>,
        dt: Option<DataType>,
    ) -> (Self, FnSig) {
        let (mut s, _) = Self::new(block, tables, dt);
        if args.len() > 0 {
            for arg in args {
                // dprintln!("{:?}, ", arg);
                let sym = arg.r.unwrap();
                let ty = Ty::from_dt(arg.ty.expect("WHY DT ISNOT DETERMINED"));
                s.get_ty(&sym);
                s.bind(sym, ty, Some(arg.ident.to_string()));
            }
        }
        (
            s,
            FnSig::new(
                args,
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
        self.blocks.sort_by(|a, b| a.index.cmp(&b.index))
    }
    fn eval(&mut self, node: &mut Box<Node>) -> Option<Rvalue> {
        // dprintln!("eval {:#?}", node);
        let v = match &mut **node {
            Node::ReturnExpr { node, .. } => {
                let rv_op = self.eval(node);
                // If there a value determine the type and store it, if not then void is returned
                let tmp = if rv_op.is_some() {
                    let rv = match rv_op {
                        Some(e) => e,
                        None => dpanic!("How did this happen?: {:#?}", rv_op),
                    };
                    let tmp = match &rv {
                        Rvalue::Use(operand) => match operand {
                            Operand::Ref(e) | Operand::Copy(e) => e.clone(),
                            Operand::Const(_) => {
                                let ty = self.get_ty_from_rvalue(&rv);
                                let tmp = self.new_tmp(ty);
                                let stmt = Statement::Assign(Operand::Ref(tmp), rv);
                                self.get_block().stmts.push(stmt);
                                tmp
                            }
                        },
                        _ => dpanic!("Unexpected value"),
                    };
                    Some(tmp.clone())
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
            | Node::CallExpr { .. } => Some(Rvalue::Use(self.eval_oper(node))),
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
                if (self.get_block().terminator.is_none()
                    || !matches!(self.get_block().terminator, Some(Terminator::Return { .. })))
                    && last.is_none()
                {
                    let id = self.new_tmp(Ty::Void);
                    self.get_block().terminator = Some(Terminator::Return { target: Some(id) });
                }
                last
            }
            //
            Node::DataType(..) => dpanic!("This DataType shouldn't happen"),
            Node::Program { .. } => todo!("This Program shouldn't happen"),
            _ => None,
        };
        // dprintln!("v {:#?}", v);
        v
    }
    pub fn eval_decl(&mut self, node: &mut Box<Node>) -> Option<Rvalue> {
        match &mut **node {
            Node::LetDecl { decl, value, .. } | Node::ConstDecl { decl, value, .. } => {
                let sym = decl
                    .r
                    .expect("Unexpected error. how does the variable is not referenced yet?");
                // dprintln!("decl: {:#?}", decl);
                let ty = self.get_ty(&sym);
                let name = if decl.ident.is_empty() {
                    None
                } else {
                    Some(String::from(decl.ident.as_str()))
                };
                let id = self.bind(sym, ty, name);
                let v = self.eval(value);
                if v.is_none() {
                    dpanic!("Value as NONE !!!! {:#?}", value)
                }
                // dprintln!("VV {:?}:", v);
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
                        Some(String::from(name.as_str()))
                    };
                    match self.eval(value) {
                        n => {
                            if n.is_some() {
                                let id = self.bind(sym, ty, _name);
                                let stmt = Statement::Assign(Operand::Ref(id), n.unwrap());
                                self.get_block().stmts.push(stmt);
                            }
                        }
                    }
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
                // dprintln!("DDDD {:?}", rv.clone());
                self.get_block()
                    .stmts
                    .push(Statement::Assign(_ref.clone(), rv.clone()));
                Rvalue::Use(_ref)
            }
        }
    }
    pub fn eval_oper(&mut self, node: &mut Box<Node>) -> Operand {
        match &mut **node {
            Node::IntLit { .. } | Node::FloatLit { .. } | Node::BooleanLit { .. } => {
                Operand::Const(self.eval_lit(node))
            }
            Node::IdentExpr { r, .. } => {
                let mut id = None;
                if let Some(re) = r {
                    // dprintln!("Sym: {:#?}", re);
                    // dprintln!("Sym in symtable: {:#?}", self.sym_table.get(re));
                    if let Some(d) = self.sym_table.get(re) {
                        id = Some(d);
                    }
                }
                if id.is_none() {
                    dpanic!("What?????? identifier not stored???: {:#?}", node);
                }
                Operand::Ref(*id.unwrap())
            }
            Node::BinaryExpr {
                op, left, right, ..
            } => {
                let _left = self.eval_oper(left);
                let _right = self.eval_oper(right);
                if let Rvalue::Use(oper) =
                    self.eval_rvalue(Rvalue::BinaryOp(BinOp::from_op(*op), _left, _right))
                {
                    oper
                } else {
                    dpanic!("SSS ERROR {:?}", node)
                }
            }
            Node::UnaryExpr { op, node, ty, .. } => match op {
                Operator::PostIncrement
                | Operator::PostDecrement
                | Operator::PreIncrement
                | Operator::PreDecrement => {
                    let _ty = Ty::from_dt((*ty).unwrap());
                    let copy_id = match self.eval_oper(node) {
                        Operand::Ref(e) => e,
                        Operand::Copy(e) => e,
                        _ => {
                            dpanic!("Cannot increment literal, please use variable instead");
                        }
                    };
                    let binop = if *op == Operator::PostIncrement || *op == Operator::PreIncrement {
                        Add
                    } else {
                        Sub
                    };
                    if matches!(*op, Operator::PostIncrement | Operator::PostDecrement) {
                        let id = self.new_tmp(_ty.clone());
                        self.get_block().stmts.push(Statement::Assign(
                            Operand::Ref(id),
                            Rvalue::Use(Operand::Copy(copy_id)),
                        ));
                        self.get_block().stmts.push(Statement::Assign(
                            Operand::Ref(copy_id),
                            Rvalue::BinaryOp(
                                binop,
                                Operand::Ref(copy_id),
                                Operand::Const(Constant::new(Literal::Int(1), _ty)),
                            ),
                        ));
                        Operand::Ref(id)
                    } else {
                        let rv = Rvalue::BinaryOp(
                            binop,
                            Operand::Ref(copy_id),
                            Operand::Const(Constant::new(Literal::Int(1), _ty)),
                        );
                        self.get_block()
                            .stmts
                            .push(Statement::Assign(Operand::Ref(copy_id), rv));
                        Operand::Copy(copy_id)
                    }
                }
                _ => {
                    let oper = self.eval_oper(node);
                    if let Rvalue::Use(oper) =
                        self.eval_rvalue(Rvalue::UnaryOp(UnOp::from_op(*op), oper))
                    {
                        oper
                    } else {
                        dpanic!("SSS ERROR {:?}", node)
                    }
                }
            },
            Node::CallExpr { ident, args, r, .. } => {
                if let Node::IdentExpr { name, .. } = &**ident {
                    // dprintln!("R CALL {:#?}", ident);
                    let sym =
                        r.expect("Unexpected error. how does the variable is not referenced yet?");
                    // dprintln!("Sym of fun: {:#?}", sym);
                    let ty;
                    let return_local;
                    {
                        let fn_id = self.fns.as_mut().unwrap().get(&sym);
                        if fn_id.is_none() {
                            // dprintln!("tables {:#?}", self.tables);
                            dpanic!("Function is not declared??")
                        }
                        let fn_ty = self.sigs.as_mut().unwrap()[*fn_id.unwrap()].clone();
                        ty = fn_ty.ty;
                    }
                    if ty.is_none() {
                        return_local = self.new_tmp(Ty::Void);
                    } else {
                        return_local = self.new_tmp(ty.clone().unwrap());
                    }
                    let mut _args = vec![];
                    for arg in args {
                        _args.push(self.eval_oper(arg));
                    }
                    let block_id = self.blocks.len();
                    let return_block =
                        BasicBlock::new(Some(Terminator::Goto { target: 0 }), block_id);
                    let terminator = Terminator::Call {
                        fun: String::from(name.as_str()),
                        args: _args,
                        dest: return_local,
                        target: block_id,
                    };
                    self.get_block().terminator = Some(terminator);
                    self.blocks.push(return_block);
                    self.next_block();

                    return Operand::Ref(return_local);
                }
                dpanic!("RR")
            }
            _ => dpanic!("SSS ERROR {:?}", node),
        }
    }
    pub fn eval_lit(&mut self, node: &mut Box<Node>) -> Constant {
        let (lit, ty) = match &**node {
            Node::IntLit { v, ty, .. } => (Literal::Int(*v), Ty::from_dt(*ty)),
            Node::FloatLit { v, ty, .. } => (Literal::Float(*v), Ty::from_dt(*ty)),
            Node::BooleanLit { v, .. } => (Literal::Bool(*v), Ty::Boolean),
            _ => dpanic!("Shouldn't exist Literal"),
        };
        Constant::new(lit, ty)
    }
    fn lookup(&mut self, id: &u32, depth: &usize) -> (SymbolRef, Ty) {
        let tables = self.tables.lock().unwrap();
        let table = match tables.get(depth.clone()) {
            Some(table) => table.clone(),
            None => dpanic!("Unexpected error. This table doesn't exist"),
        };
        let cp_table = table.lock().unwrap();
        let sym = match cp_table.get(&id) {
            Some(s) => s.lock().unwrap(),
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
    pub fn get_locals(&self) -> &Vec<LocalDecl> {
        &self.locals
    }
    pub fn get_blocks(&self) -> &Vec<BasicBlock> {
        &self.blocks
    }
    pub fn get_terminator(&self) -> usize {
        self.terminator
    }
}

impl<'a> Debug for BodyBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !f.alternate() {
            for (i, block) in self.blocks.iter().enumerate() {
                if i != self.terminator {
                    write!(f, "\n{:?}", block)?
                }
            }
            return write!(f, "{:?}}}", self.blocks[self.terminator]);
        }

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
        Ok(())
    }
}
