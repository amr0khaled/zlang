use std::fmt::Debug;

use crate::{analyzer::symbol::SymbolType, lexer::types::TokenType, parser::error::DataTypeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    pub fn from_token(token: TokenType) -> Self {
        match token {
            TokenType::U8 => Self::Unsigned8,
            TokenType::U16 => Self::Unsigned16,
            TokenType::U32 => Self::Unsigned32,
            TokenType::U64 => Self::Unsigned64,
            TokenType::I8 => Self::Signed8,
            TokenType::I16 => Self::Signed16,
            TokenType::I32 => Self::Signed32,
            TokenType::I64 => Self::Signed64,
            TokenType::F32 => Self::Float32,
            TokenType::F64 => Self::Float64,
            TokenType::Bool => Self::Boolean,
            _ => panic!("Syntax error: Expected datatype, got {:?}", token),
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
