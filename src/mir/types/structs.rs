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

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{
    analyzer::{
        scope::{ScopeList, ScopeRes},
        symbol::SymbolType,
    },
    dpanic,
    parser::{
        node::{DataType, Node, SymbolRef},
        ops::Operator,
    },
};

pub type BlockId = u32;
pub type LocalId = u32;
pub type FnId = u32;

pub struct LocalDecl {
    pub name: Option<String>,
    pub ty: Ty,
}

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

pub enum Operand {
    Ref(LocalId),
    Copy(LocalId),
    Const(Constant),
}
pub enum Literal {
    Int(i128),
    Float(f64),
    Bool(bool),
}
pub struct Constant {
    pub value: Literal,
    pub ty: Ty,
}

pub struct BasicBlock {
    stmts: Vec<Statement>,
    terminator: Terminator,
}

pub enum Statement {
    Assign(Operand, Rvalue),
}

pub enum Rvalue {
    Use(Operand),
    BinaryOp(BinOp, Operand, Operand),
    UnaryOp(UnOp, Operand),
}

pub enum Terminator {
    Goto {
        target: u32,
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
    Return,
}
#[derive(Debug, Clone, PartialEq)]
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
    Uninitialized,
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
            DataType::Dynamic | DataType::Void => dpanic!("Unsupported Ty"),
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
            SymbolType::Uninitialized | SymbolType::Fn { .. } => dpanic!("Unsupported Ty"),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct FnSig {
    compile_params: Vec<Ty>,
    runtime_params: Vec<Ty>,
    ret_ty: Option<Ty>,
}
