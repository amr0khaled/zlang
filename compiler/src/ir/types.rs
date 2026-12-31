use std::{any::Any, fmt::Debug};

use z_common::dpanic;

use crate::mir::types::structs::{Constant, FnSig, Literal, Operand, Ty};

#[derive(Clone, PartialEq)]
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
    pub fn from_ty(ty: Option<&Ty>) -> Self {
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
    #[allow(dead_code)]
    pub fn from_fn(ty: Ty) -> (Self, Vec<Self>) {
        match ty {
            Ty::Fn(fn_sig) => {
                let FnSig { ty, params } = *fn_sig;
                let mut _params = vec![];
                for _ty in params.iter() {
                    _params.push(Self::from_ty(Some(_ty)));
                }
                (Self::from_ty(ty.as_ref()), _params)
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
    pub fn to_align(&self) -> &str {
        match self {
            IrTy::Void => "",
            IrTy::I8 | IrTy::U8 | IrTy::Bool => "1",
            IrTy::I16 | IrTy::U16 => "2",
            IrTy::I32 | IrTy::U32 | IrTy::Float => "4",
            IrTy::I64 | IrTy::U64 | IrTy::Double => "8",
        }
    }
    pub fn is_unsigned(&self) -> bool {
        match self {
            Self::U8 | Self::U16 | Self::U32 | Self::U64 => true,
            _ => false,
        }
    }
    pub fn is_float(&self) -> bool {
        match self {
            Self::Float | Self::Double => true,
            _ => false,
        }
    }
    pub fn is_bool(&self) -> bool {
        match self {
            Self::Bool => true,
            _ => false,
        }
    }
    pub fn is_void(&self) -> bool {
        match self {
            Self::Void => true,
            _ => false,
        }
    }
}

pub trait Id: Debug {
    fn id(&self) -> Option<&u32>;
    fn as_any(&self) -> &dyn Any;
}

#[derive(Debug)]
pub enum Place {
    Ref(u32),
    Copy(u32),
    Tmp(u32),
}

impl Place {
    pub const fn oper(oper: &Operand) -> Self {
        match oper {
            Operand::Ref(r) => Self::Ref(*r),
            Operand::Copy(r) => Self::Copy(*r),
            Operand::Const(_) => dpanic!("Cannot parse literal as reference"),
        }
    }
}

impl Id for Place {
    fn id(&self) -> Option<&u32> {
        match self {
            Place::Ref(r) | Place::Tmp(r) | Place::Copy(r) => Some(r),
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
pub enum Value {
    Ref(u32),
    Copy(u32),
    Tmp(u32),
    Const(Constant),
}

impl Value {
    pub fn id(&self) -> Option<&u32> {
        match self {
            Value::Ref(r) | Value::Tmp(r) | Value::Copy(r) => Some(r),
            Value::Const(_) => None,
        }
    }
    pub fn oper(oper: &Operand) -> Self {
        match oper {
            Operand::Ref(r) => Self::Ref(*r),
            Operand::Copy(r) => Self::Copy(*r),
            Operand::Const(constant) => Self::Const(constant.clone()),
        }
    }
    pub fn to_place(&self) -> Place {
        match self {
            Value::Ref(r) => Place::Ref(*r),
            Value::Copy(r) => Place::Copy(*r),
            Value::Tmp(r) => Place::Tmp(*r),
            Value::Const(_) => dpanic!("This isn't a reference"),
        }
    }
    pub fn lit(&self) -> String {
        let Value::Const(Constant { value, .. }) = self else {
            dpanic!("This is a reference not a literal")
        };
        match value {
            Literal::Int(v) => format!("{}", v),
            Literal::Float(v) => format!("{}", v),
            Literal::Bool(v) => String::from(if *v { "true" } else { "false" }),
        }
    }
    pub fn lit_ty(&self) -> IrTy {
        let Value::Const(Constant { ty, .. }) = self else {
            dpanic!("This is a reference not a literal")
        };
        IrTy::from_ty(Some(ty))
    }
}
impl Id for Value {
    fn id(&self) -> Option<&u32> {
        match self {
            Value::Ref(r) | Value::Tmp(r) | Value::Copy(r) => Some(r),
            Value::Const(_) => None,
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

// Function type
// <returntype> (<parameter list>)
