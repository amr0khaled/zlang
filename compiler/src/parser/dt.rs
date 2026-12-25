use std::fmt::Debug;

use z_common::dformat;

use crate::{
    analyzer::symbol::SymbolType,
    lexer::types::TokenType,
    parser::{
        error::{DataTypeError, Range},
        node::Node,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DataType {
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
    Dynamic,
    Void,
    Error(DataTypeError),
}

impl DataType {
    pub fn from_symbol(sym: Option<SymbolType>) -> Option<Self> {
        if sym.is_none() {
            return None;
        }
        match sym.unwrap() {
            SymbolType::Unsigned8 => Some(Self::Unsigned8),
            SymbolType::Signed8 => Some(Self::Signed8),
            SymbolType::Unsigned16 => Some(Self::Unsigned16),
            SymbolType::Signed16 => Some(Self::Signed16),
            SymbolType::Unsigned32 => Some(Self::Unsigned32),
            SymbolType::Signed32 => Some(Self::Signed32),
            SymbolType::Unsigned64 => Some(Self::Unsigned64),
            SymbolType::Signed64 => Some(Self::Signed64),
            SymbolType::Float32 => Some(Self::Float32),
            SymbolType::Float64 => Some(Self::Float64),
            SymbolType::Boolean => Some(Self::Boolean),
            SymbolType::Uninitialized => Some(Self::Dynamic),
            _ => None,
        }
    }
    pub fn from_token(token: TokenType) -> (Self, Option<DataTypeError>) {
        match token {
            TokenType::U8 => (Self::Unsigned8, None),
            TokenType::U16 => (Self::Unsigned16, None),
            TokenType::U32 => (Self::Unsigned32, None),
            TokenType::U64 => (Self::Unsigned64, None),
            TokenType::I8 => (Self::Signed8, None),
            TokenType::I16 => (Self::Signed16, None),
            TokenType::I32 => (Self::Signed32, None),
            TokenType::I64 => (Self::Signed64, None),
            TokenType::F32 => (Self::Float32, None),
            TokenType::F64 => (Self::Float64, None),
            TokenType::Bool => (Self::Boolean, None),
            _ => (Self::Void, Some(DataTypeError::new("", Range::empty(), ""))),
        }
    }
    //pub fn from_symbol(ty: SymbolType) -> Self {
    //    match ty {
    //        SymbolType::Unsigned8 => Self::Unsigned8,
    //        SymbolType::Unsigned16 => Self::Unsigned16,
    //        SymbolType::Unsigned32 => Self::Unsigned32,
    //        SymbolType::Unsigned64 => Self::Unsigned64,
    //        SymbolType::Signed8 => Self::Signed8,
    //        SymbolType::Signed16 => Self::Signed16,
    //        SymbolType::Signed32 => Self::Signed32,
    //        SymbolType::Signed64 => Self::Signed64,
    //        SymbolType::Float32 => Self::Float32,
    //        SymbolType::Float64 => Self::Float64,
    //        SymbolType::Boolean => Self::Boolean,
    //        _ => panic!("Syntax error: Expected datatype, got {:?}", ty),
    //    }
    //}
    pub fn get_size(&self) -> usize {
        match self {
            DataType::Unsigned8 | DataType::Signed8 => 1,
            DataType::Unsigned16 | DataType::Signed16 => 2,
            DataType::Unsigned32 | DataType::Signed32 | DataType::Float32 => 4,
            DataType::Unsigned64 | DataType::Signed64 | DataType::Float64 => 8,
            DataType::Boolean => 1,
            DataType::Dynamic => 0,
            DataType::Void => 0,
            DataType::Error(..) => 0,
        }
    }
    pub fn is_unsigned(&self) -> bool {
        match self {
            DataType::Unsigned8 => true,
            DataType::Unsigned16 => true,
            DataType::Unsigned32 => true,
            DataType::Unsigned64 => true,
            _ => false,
        }
    }
    pub fn is_signed(&self) -> bool {
        match self {
            DataType::Signed8 => true,
            DataType::Signed16 => true,
            DataType::Signed32 => true,
            DataType::Signed64 => true,
            DataType::Float32 => true,
            DataType::Float64 => true,
            _ => false,
        }
    }
}
impl Debug for DataType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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
            Self::Dynamic => write!(f, "dyn"),
            Self::Void => write!(f, "()"),
            Self::Error(arg0) => f.debug_tuple("Error").field(arg0).finish(),
        }
    }
}
