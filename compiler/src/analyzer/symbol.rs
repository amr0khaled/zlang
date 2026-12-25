use std::{
    collections::HashMap,
    fmt::Debug,
    hash::Hash,
    sync::{Arc, Mutex},
};

use crate::{
    analyzer::gen_ident_id,
    parser::{dt::DataType, node::Ident},
};

#[derive(Clone, PartialEq)]
pub enum SymbolType {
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
    Fn {
        params: Vec<SymbolType>,
        ty: Box<Option<SymbolType>>,
    },
}

impl SymbolType {
    pub fn is_literal(&self) -> bool {
        match self {
            SymbolType::Uninitialized => false,
            _ => true,
        }
    }
    pub fn is_bool(&self) -> bool {
        match self {
            SymbolType::Boolean => true,
            _ => false,
        }
    }
    pub fn is_initialized(&self) -> bool {
        match self {
            SymbolType::Uninitialized => false,
            _ => true,
        }
    }
    pub fn from_datatype(dt: Option<DataType>) -> Option<Self> {
        if dt.is_none() {
            return None;
        }
        match dt.unwrap() {
            DataType::Unsigned8 => Some(Self::Unsigned8),
            DataType::Signed8 => Some(Self::Signed8),
            DataType::Unsigned16 => Some(Self::Unsigned16),
            DataType::Signed16 => Some(Self::Signed16),
            DataType::Unsigned32 => Some(Self::Unsigned32),
            DataType::Signed32 => Some(Self::Signed32),
            DataType::Unsigned64 => Some(Self::Unsigned64),
            DataType::Signed64 => Some(Self::Signed64),
            DataType::Float32 => Some(Self::Float32),
            DataType::Float64 => Some(Self::Float64),
            DataType::Boolean => Some(Self::Boolean),
            DataType::Dynamic => Some(Self::Uninitialized),
            _ => None,
        }
    }
}
impl Debug for SymbolType {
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
            Self::Uninitialized => write!(f, "()"),
            Self::Fn { params, ty } => {
                write!(
                    f,
                    "{:?}",
                    if ty.is_some() {
                        ty.clone().unwrap()
                    } else {
                        SymbolType::Uninitialized
                    }
                )?;
                let it = params.iter();
                let len = it.len();
                if len > 0 {
                    write!(f, "<-(")?;
                    for (i, param) in params.iter().enumerate() {
                        if i == len - 1 {
                            write!(f, "{:?}", param)?;
                        } else {
                            write!(f, "{:?}, ", param)?;
                        }
                    }
                    return write!(f, ")");
                }
                Ok(())
            }
        }
    }
}

pub type Key = u32;
pub type Value = Arc<Mutex<Symbol>>;

type InternalSymbolTable<K, V> = Arc<Mutex<HashMap<K, V>>>;
pub type SymbolTable = Arc<Mutex<HashMap<Key, Value>>>;

#[derive(Debug)]
#[allow(dead_code)]
pub struct Symbol {
    id: u32,
    name: Ident,
    is_const: bool,
    ty: Option<SymbolType>,
    depth: usize,
}

impl Symbol {
    pub fn new<'a>(name: &'a str, ty: Option<SymbolType>, depth: usize) -> Self {
        let id = gen_ident_id(name);
        Self {
            id,
            name: Ident::new(name),
            is_const: false,
            ty,
            depth,
        }
    }
    pub fn new_const<'a>(name: &'a str, ty: SymbolType, depth: usize) -> Self {
        let id = gen_ident_id(name);
        Self {
            id,
            name: Ident::new(name),
            is_const: true,
            ty: Some(ty),
            depth,
        }
    }
    pub fn get_type(&self) -> &Option<SymbolType> {
        &self.ty
    }
    pub fn is_const(&self) -> bool {
        self.is_const
    }
    pub fn get_id(&self) -> u32 {
        self.id
    }
    pub fn depth(&self) -> usize {
        self.depth
    }
}

unsafe impl Sync for Symbol {}
unsafe impl Send for Symbol {}

pub trait Store<K, V> {
    type K;
    type V;
    fn new_map(&mut self) -> (InternalSymbolTable<K, V>, usize);
    fn get(&self, depth: usize) -> Option<InternalSymbolTable<K, V>>;
    fn get_value(&self, depth: usize, key: K) -> Option<V>;
    fn insert_value(&mut self, depth: usize, key: K, value: V);
    fn push(&mut self, value: InternalSymbolTable<K, V>);
    fn pop(&mut self) -> Option<InternalSymbolTable<K, V>>;
    fn len(&self) -> usize;
}

#[derive(Debug)]
pub struct SymbolStore<K, V> {
    vec: Vec<InternalSymbolTable<K, V>>,
}

impl<K: Eq + Hash, V: Clone> SymbolStore<K, V> {
    pub fn new() -> Self {
        Self { vec: vec![] }
    }
}

impl<K: Eq + Hash, V: Clone> Store<K, V> for SymbolStore<K, V> {
    type K = Key;
    type V = Value;
    fn new_map(&mut self) -> (InternalSymbolTable<K, V>, usize) {
        let depth = self.vec.len();
        let table = Arc::new(Mutex::new(HashMap::<K, V>::new()));
        self.vec.push(Arc::clone(&table));
        (table, depth)
    }
    fn get(&self, depth: usize) -> Option<InternalSymbolTable<K, V>> {
        self.vec.get(depth).cloned()
    }
    fn get_value(&self, depth: usize, key: K) -> Option<V> {
        if let Some(table) = self.vec.get(depth) {
            return table.lock().unwrap().get(&key).cloned();
        }
        None
    }
    fn insert_value(&mut self, depth: usize, key: K, value: V) {
        if let Some(table) = self.vec.get(depth) {
            table.lock().unwrap().insert(key, value);
        }
    }
    fn push(&mut self, value: InternalSymbolTable<K, V>) {
        self.vec.push(value)
    }
    fn pop(&mut self) -> Option<InternalSymbolTable<K, V>> {
        self.vec.pop()
    }

    fn len(&self) -> usize {
        self.vec.len()
    }
}
