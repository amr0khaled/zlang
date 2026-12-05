use z_common::dpanic;

use crate::mir::types::structs::{FnSig, Ty};

pub enum IrTy {
    Void,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    Float,
    Double,
    Bool,
}

impl IrTy {
    pub fn from_ty(ty: Option<Ty>) -> Self {
        if ty.is_none() {
            return Self::Void;
        }
        match ty.unwrap() {
            Ty::Unsigned8 => Self::U8,
            Ty::Signed8 => Self::I8,
            Ty::Unsigned16 => Self::U16,
            Ty::Signed16 => Self::I16,
            Ty::Unsigned32 => Self::U32,
            Ty::Signed32 => Self::I32,
            Ty::Unsigned64 => Self::U64,
            Ty::Signed64 => Self::I64,
            Ty::Float32 => Self::Float,
            Ty::Float64 => Self::Double,
            Ty::Boolean => Self::Bool,
            Ty::Void => Self::Void,
            _ => dpanic!("This shouldn't happen"),
        }
    }
    pub fn from_fn(ty: Ty) -> (Self, Vec<Self>) {
        match ty {
            Ty::Fn(fn_sig) => {
                let FnSig { ty, params } = *fn_sig;
                let mut _params = vec![];
                for _ty in params {
                    _params.push(Self::from_ty(Some(_ty)));
                }
                (Self::from_ty(ty), _params)
            }
            _ => dpanic!("This shouldn't happen"),
        }
    }
    pub fn to_ir(&self) -> &str {
        match self {
            IrTy::Void => "void",
            IrTy::I8 => "i8",
            IrTy::U8 => "u8",
            IrTy::I16 => "i16",
            IrTy::U16 => "u16",
            IrTy::I32 => "i32",
            IrTy::U32 => "u32",
            IrTy::I64 => "i64",
            IrTy::U64 => "u64",
            IrTy::Float => "float",
            IrTy::Double => "double",
            IrTy::Bool => "i1",
        }
    }
}

// Function type
// <returntype> (<parameter list>)
