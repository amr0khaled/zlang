use std::collections::HashMap;

use crate::mir::types::dtypes::DataType;

pub struct LocalDecl {
    pub id: u32,
    ty: DataType,
    is_mut: bool,
    has_value: bool,
}

impl LocalDecl {
    fn new(id: u32, ty: DataType, is_mut: bool, has_value: bool) -> Self {
        Self {
            id,
            ty,
            is_mut,
            has_value,
        }
    }
    pub fn new_mut(ty: DataType, has_value: bool) -> Self {
        Self::new(0, ty, true, has_value)
    }
    pub fn new_immut(ty: DataType, has_value: bool) -> Self {
        Self::new(0, ty, false, has_value)
    }
    pub fn set_id(&mut self, id: u32) {
        self.id = id
    }
}

pub struct GlobalDecl {
    id: u32,
    ty: DataType,
    is_mut: bool,
    value: Vec<u8>,
}

impl GlobalDecl {
    fn new(id: u32, ty: DataType, is_mut: bool, value: Vec<u8>) -> Self {
        Self {
            id,
            ty,
            is_mut,
            value,
        }
    }
    pub fn new_mut(id: u32, ty: DataType, value: Vec<u8>) -> Self {
        Self::new(id, ty, true, value)
    }
    pub fn new_immut(id: u32, ty: DataType, value: Vec<u8>) -> Self {
        Self::new(id, ty, false, value)
    }
}

pub type Vars = HashMap<u32, LocalDecl>;
pub type Globals = HashMap<u32, GlobalDecl>;
