use crate::{
    mir::types::{control::Branch, dtypes::Literal},
    parser::ops::Operator,
};

pub enum Ins {
    Unary {
        dest: u32,
        op: Op,
        rhs: Operand,
    },
    Binary {
        dest: u32,
        op: Op,
        lhs: Operand,
        rhs: Operand,
    },
    Copy {
        dest: u32,
        src: Operand,
    },
    Branch {
        ty: Branch,
    },
}

pub enum Op {
    // Arithamtic
    Add,   // +
    Sub,   // -
    Mul,   // *
    Power, // **
    Div,   // /
    Mod,   // %
    // Logical
    Not, // !
    // Binray
    BiAnd, // &
    BiOr,  // |
    BiXor, // ^
    // Comparisons
    Assign,
    Equality,                 // ==
    NotEquality,              // !=
    SignedGreaterThan,        // >
    SignedLesserThan,         // <
    SignedGreaterThanOrEqual, // >=
    SignedLesserThanOrEqual,  // <=
    GreaterThan,              // >
    LesserThan,               // <
    GreaterThanOrEqual,       // >=
    LesserThanOrEqual,        // <=
}

impl Op {
    pub fn from_operator(op: Operator) -> Vec<Self> {
        match op {
            Operator::Add => vec![Self::Add],
            Operator::Sub => vec![Self::Sub],
            Operator::Mul => vec![Self::Mul],
            Operator::Power => vec![Self::Power],
            Operator::Div => vec![Self::Div],
            Operator::Mod => vec![Self::Mod],
            Operator::Not => vec![Self::Not],
            Operator::BinaryAnd => vec![Self::BiAnd],
            Operator::BinaryOr => vec![Self::BiOr],
            Operator::BinaryXor => vec![Self::BiXor],
            Operator::Equality => vec![Self::Equality],
            Operator::NotEquality => vec![Self::NotEquality],
            Operator::GreaterThan => vec![Self::GreaterThan],
            Operator::LesserThan => vec![Self::LesserThan],
            Operator::GreaterThanOrEqual => vec![Self::GreaterThanOrEqual],
            Operator::LesserThanOrEqual => vec![Self::LesserThanOrEqual],
            Operator::Assign => vec![Self::Assign],
            Operator::AssignPlus => vec![Self::Add, Self::Assign],
            Operator::AssignMinus => vec![Self::Sub, Self::Assign],
            Operator::AssignMultiply => vec![Self::Mul, Self::Assign],
            Operator::AssignPower => vec![Self::Power, Self::Assign],
            Operator::AssignDivide => vec![Self::Div, Self::Assign],
            Operator::AssignModolus => vec![Self::Mod, Self::Assign],
            Operator::AssignBinaryAnd => vec![Self::BiAnd, Self::Assign],
            Operator::AssignBinaryOr => vec![Self::BiOr, Self::Assign],
            Operator::AssignBinaryXor => vec![Self::BiXor, Self::Assign],
            Operator::PreIncrement => vec![Self::Add, Self::Assign],
            Operator::PostIncrement => vec![Self::Assign, Self::Add],
            Operator::PreDecrement => vec![Self::Add, Self::Assign],
            Operator::PostDecrement => vec![Self::Assign, Self::Add],
            p => panic!("This cannot be happening: {:?}", p),
        }
    }
}
pub enum Operand {
    Ref(u32),
    Lit(Literal),
}
