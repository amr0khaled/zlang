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

use core::fmt;
use std::{
    cell::RefCell,
    collections::HashMap,
    fmt::{Debug, DebugStruct, Result, format},
    rc::Rc,
};

use rand::seq::index;

use crate::{
    analyzer::{
        scope::{ScopeList, ScopeRes},
        symbol::SymbolType,
    },
    dpanic,
    mir::types::structs::Ty::Void,
    parser::{
        node::{BoundVar, DataType, Node, SymbolRef},
        ops::Operator,
    },
};

pub type BlockId = usize;
pub type LocalId = u32;
pub type FnId = usize;

pub struct LocalDecl {
    pub name: Option<String>,
    pub index: u32,
    pub ty: Ty,
}
impl Debug for LocalDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = if self.name.is_none() {
            format_args!("_{}", self.index)
        } else {
            format_args!("_{} debug({})", self.index, self.name.clone().unwrap())
        };
        f.debug_struct(format!("let {}: {:?}", name, self.ty).as_str())
            .finish()
    }
}
#[derive(Debug, Clone, Copy)]
pub enum BinOp {
    // Arithamtic
    Add,   // +
    Sub,   // -
    Mul,   // *
    Power, // **
    Div,   // /
    Mod,   // %
    // Binray
    BiAnd, // &
    BiOr,  // |
    BiXor, // ^
    // TODO: Think of a way to include Not as Invert
    // Comparisons
    Equality,           // ==
    NotEquality,        // !=
    GreaterThan,        // >
    LesserThan,         // <
    GreaterThanOrEqual, // >=
    LesserThanOrEqual,  // <=
}

impl BinOp {
    pub fn from_op(op: Operator) -> Self {
        match op {
            Operator::Add => Self::Add,
            Operator::Sub => Self::Sub,
            Operator::Mul => Self::Mul,
            Operator::Power => Self::Power,
            Operator::Div => Self::Div,
            Operator::Mod => Self::Mod,
            Operator::BinaryAnd => Self::BiAnd,
            Operator::BinaryOr => Self::BiOr,
            Operator::BinaryXor => Self::BiXor,
            Operator::Equality => Self::Equality,
            Operator::NotEquality => Self::NotEquality,
            Operator::GreaterThan => Self::GreaterThan,
            Operator::LesserThan => Self::LesserThan,
            Operator::GreaterThanOrEqual => Self::GreaterThanOrEqual,
            Operator::LesserThanOrEqual => Self::LesserThanOrEqual,
            _ => dpanic!("Unknown binary operator {:#?}", op),
        }
    }
    pub fn from_assign(op: Operator) -> Self {
        match op {
            Operator::AssignPlus => Self::Add,
            Operator::AssignMinus => Self::Sub,
            Operator::AssignMultiply => Self::Mul,
            Operator::AssignPower => Self::Power,
            Operator::AssignDivide => Self::Div,
            Operator::AssignModolus => Self::Mod,
            Operator::AssignBinaryAnd => Self::BiAnd,
            Operator::AssignBinaryOr => Self::BiOr,
            Operator::AssignBinaryXor => Self::BiXor,
            _ => dpanic!("Unknown assign operator {:#?}", op),
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub enum UnOp {
    Not, // !
    PostIncrement,
    PostDecrement,
    PreIncrement,
    PreDecrement,
}

impl UnOp {
    pub fn from_op(op: Operator) -> Self {
        match op {
            Operator::Not => Self::Not,
            Operator::PreIncrement => Self::PreIncrement,
            Operator::PostIncrement => Self::PostIncrement,
            Operator::PreDecrement => Self::PreDecrement,
            Operator::PostDecrement => Self::PostDecrement,
            _ => dpanic!("Unknown operator {:#?}", op),
        }
    }
}

#[derive(Clone)]
pub enum Operand {
    Ref(LocalId),
    Copy(LocalId),
    Const(Constant),
}
impl Debug for Operand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        match self {
            Self::Ref(arg0) => {
                let _ = f.write_str("_");
                arg0.fmt(f)
            }
            Self::Copy(arg0) => {
                let _ = f.write_str("copy _");
                arg0.fmt(f)
            }
            Self::Const(arg0) => arg0.fmt(f),
        }
    }
}
#[derive(Clone, Copy)]
pub enum Literal {
    Int(i128),
    Float(f64),
    Bool(bool),
}
impl Debug for Literal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        match self {
            Self::Int(arg0) => arg0.fmt(f),
            Self::Float(arg0) => arg0.fmt(f),
            Self::Bool(arg0) => arg0.fmt(f),
        }
    }
}
#[derive(Clone)]
pub struct Constant {
    pub value: Literal,
    pub ty: Ty,
}

impl Constant {
    pub fn new(value: Literal, ty: Ty) -> Self {
        Self { value, ty }
    }
}

impl Debug for Constant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        self.value.fmt(f)
    }
}

pub struct BasicBlock {
    pub stmts: Vec<Statement>,
    pub index: usize,
    pub terminator: Option<Terminator>,
}

impl BasicBlock {
    pub fn new(terminator: Option<Terminator>, index: usize) -> Self {
        Self {
            stmts: vec![],
            index,
            terminator,
        }
    }
}

impl Debug for BasicBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = format!("bb{}", self.index);
        let stmts = self.stmts.clone();
        if !f.alternate() {
            write!(f, "{}: [", name)?;
            for item in &stmts {
                write!(f, "{:?} ", item)?;
            }
            return write!(f, "{:?}]", self.terminator.clone().unwrap());
        }

        writeln!(f, "{}: [", name)?;
        for item in &stmts {
            for line in format!("{:#?}", item).lines() {
                writeln!(f, "    {line}")?;
            }
        }
        if self.terminator.is_some() {
            for line in format!("{:#?}", self.terminator.clone().unwrap()).lines() {
                writeln!(f, "    {line}")?;
            }
        }
        writeln!(f, "]")
    }
}

#[derive(Clone)]
pub enum Statement {
    Assign(Operand, Rvalue),
}

impl Debug for Statement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        match self {
            Self::Assign(arg0, arg1) => f
                .debug_tuple(&format!("{:#?} = {:#?}", arg0, arg1))
                .finish(),
        }
    }
}
#[derive(Clone)]
pub enum Rvalue {
    Use(Operand),
    BinaryOp(BinOp, Operand, Operand),
    UnaryOp(UnOp, Operand),
}
impl Debug for Rvalue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Use(arg0) => arg0.fmt(f),
            Self::BinaryOp(arg0, arg1, arg2) => {
                writeln!(f, "{:?}({:?}, {:?})", arg0, arg1, arg2)
            }
            Self::UnaryOp(arg0, arg1) => writeln!(f, "{:?}({:?})", arg0, arg1),
        }
    }
}

#[derive(Clone)]
pub enum Terminator {
    Goto {
        target: BlockId,
    },
    SwitchInt {
        discr: Operand,
        targets: Vec<(u64, BlockId)>,
        otherwise: BlockId,
    },
    Call {
        fun: String,
        compile_args: Vec<Operand>,
        runtime_args: Vec<Operand>,
        dest: LocalId,
        target: BlockId,
    },
    Return {
        target: Option<LocalId>,
    },
}
impl Debug for Terminator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        match self {
            Self::Goto { target } => f
                .debug_struct("goto")
                .field("target", &format_args!("bb{}", target))
                .finish(),
            Self::SwitchInt {
                discr,
                targets,
                otherwise,
            } => f
                .debug_struct("switchInt")
                .field("discr", discr)
                .field("targets", targets)
                .field("otherwise", otherwise)
                .finish(),
            Self::Call {
                fun,
                compile_args,
                runtime_args,
                target,
                ..
            } => f
                .debug_struct("call")
                .field("fun", fun)
                .field("cargs", compile_args)
                .field("rargs", runtime_args)
                .field("target", target)
                .finish(),
            Self::Return { target: value } => f
                .debug_struct("return")
                .field("target", &format_args!("_{}", &value.unwrap()))
                .finish(),
        }
    }
}
#[derive(Clone, PartialEq)]
pub enum Ty {
    Unsigned8,
    Signed8,
    Unsigned16,
    Signed16,
    Unsigned32,
    Signed32,
    Unsigned64,
    Signed64,
    Float32,
    Float64,
    Boolean,
    Void,
    Infer,
    Fn(Box<FnSig>),
}

impl Ty {
    pub fn from_dt(dt: DataType) -> Self {
        match dt {
            DataType::Unsigned8 => Self::Unsigned8,
            DataType::Signed8 => Self::Signed8,
            DataType::Unsigned16 => Self::Unsigned16,
            DataType::Signed16 => Self::Signed16,
            DataType::Unsigned32 => Self::Unsigned32,
            DataType::Signed32 => Self::Signed32,
            DataType::Unsigned64 => Self::Unsigned64,
            DataType::Signed64 => Self::Signed64,
            DataType::Float32 => Self::Float32,
            DataType::Float64 => Self::Float64,
            DataType::Boolean => Self::Boolean,
            DataType::Void => Ty::Void,
            DataType::Dynamic => dpanic!("Unsupported Ty"),
        }
    }
    pub fn from_st(ty: SymbolType) -> Self {
        match ty {
            SymbolType::Unsigned8 => Self::Unsigned8,
            SymbolType::Signed8 => Self::Signed8,
            SymbolType::Unsigned16 => Self::Unsigned16,
            SymbolType::Signed16 => Self::Signed16,
            SymbolType::Unsigned32 => Self::Unsigned32,
            SymbolType::Signed32 => Self::Signed32,
            SymbolType::Unsigned64 => Self::Unsigned64,
            SymbolType::Signed64 => Self::Signed64,
            SymbolType::Float32 => Self::Float32,
            SymbolType::Float64 => Self::Float64,
            SymbolType::Boolean => Self::Boolean,
            SymbolType::Uninitialized => Ty::Void,
            SymbolType::Fn { .. } => dpanic!("Unsupported Ty"),
        }
    }
}
impl Debug for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        match self {
            Self::Unsigned8 => write!(f, "u8"),
            Self::Signed8 => write!(f, "i8"),
            Self::Unsigned16 => write!(f, "u16"),
            Self::Signed16 => write!(f, "i16"),
            Self::Unsigned32 => write!(f, "u32"),
            Self::Signed32 => write!(f, "i32"),
            Self::Unsigned64 => write!(f, "u64"),
            Self::Signed64 => write!(f, "i64"),
            Self::Float32 => write!(f, "f32"),
            Self::Float64 => write!(f, "f64"),
            Self::Boolean => write!(f, "bool"),
            Self::Void => write!(f, ""),
            Self::Infer => write!(f, "Infer"),
            Self::Fn(arg0) => arg0.fmt(f),
        }
    }
}
#[derive(Clone, PartialEq)]
pub struct FnSig {
    pub compile_params: Vec<Ty>,
    pub runtime_params: Vec<Ty>,
    pub ret_ty: Option<Ty>,
}
impl Debug for FnSig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        write!(f, "fn")?;
        if self.ret_ty.is_some() && self.ret_ty.clone().unwrap() != Ty::Void {
            write!(f, ": {:?}", self.ret_ty.clone().unwrap())?;
        }
        write!(f, "{:?}", self.compile_params)?;
        write!(f, "(")?;
        let it = self.runtime_params.iter();
        let len = it.len();
        for (i, param) in it.enumerate() {
            if i == len - 1 {
                write!(f, "{:?}", param)?;
            } else {
                write!(f, "{:?}, ", param)?;
            }
        }
        write!(f, ")")
    }
}

impl FnSig {
    pub fn new(
        compile_params: &Vec<BoundVar>,
        runtime_params: &Vec<BoundVar>,
        ret_ty: Option<Ty>,
    ) -> Self {
        let mut com: Vec<Ty> = vec![];
        let mut run: Vec<Ty> = vec![];
        for param in compile_params {
            com.push(if param.ty.is_some() {
                Ty::from_dt(param.ty.unwrap())
            } else {
                Ty::Void
            });
        }
        for param in runtime_params {
            run.push(if param.ty.is_some() {
                Ty::from_dt(param.ty.unwrap())
            } else {
                Ty::Void
            });
        }
        Self {
            compile_params: com,
            runtime_params: run,
            ret_ty,
        }
    }
}
