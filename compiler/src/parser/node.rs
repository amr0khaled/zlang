use std::fmt::{Debug, Display};

use crate::{
    lexer::{Token, types::TokenType},
    parser::{
        dt::DataType,
        error::{ParserError, Range, Span},
        ops::Operator,
    },
};

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct NodeDetails {
    range: Range,
    kind: TokenType,
    ptr: *const u8,
}

impl NodeDetails {
    pub fn new(range: Range, kind: TokenType, ptr: *const u8) -> Self {
        Self { range, kind, ptr }
    }
    pub fn log(&self) -> String {
        let Span { row: line, col } = self.range.start;
        format!("Line {}:{}", line, col)
    }
    pub fn range(&self) -> Range {
        self.range
    }
    pub fn set_range(&mut self, range: Range) {
        self.range = range
    }
    pub fn increase_end(&mut self, count: usize) {
        self.range.end.col += count;
    }
    pub fn start(&mut self) -> &mut Span {
        &mut self.range.start
    }
    pub fn end(&mut self) -> &mut Span {
        &mut self.range.end
    }
    pub fn ptr(&self) -> *const u8 {
        self.ptr
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Ident {
    ptr: *const u8,
    bytes_len: usize,
    count: usize,
    utf16_count: usize,
}

impl<'a> Ident {
    pub fn new(pointer: &'a str) -> Self {
        let ptr = pointer.as_ptr();
        let count = pointer.chars().count();
        let bytes_len = pointer.len();
        let utf16_count = pointer.encode_utf16().count();
        Self {
            ptr,
            count,
            bytes_len,
            utf16_count,
        }
    }
    pub fn as_str(&self) -> &str {
        unsafe {
            let bytes = core::slice::from_raw_parts(self.ptr, self.bytes_len);
            str::from_utf8_unchecked(bytes)
        }
    }
    pub fn into_str<'b>(self) -> &'b str {
        unsafe {
            let bytes = core::slice::from_raw_parts(self.ptr, self.bytes_len);
            core::str::from_utf8_unchecked(bytes)
        }
    }
    pub fn as_ptr(&self) -> *const u8 {
        self.ptr
    }
    pub fn utf16_count(&self) -> usize {
        self.utf16_count
    }
    pub fn count(&self) -> usize {
        self.count
    }
    pub fn len(&self) -> usize {
        self.bytes_len
    }
    pub fn is_empty(&self) -> bool {
        self.bytes_len == 0
    }
    pub fn replace(&mut self, pointer: &'a str) {
        let id = Self::new(pointer);
        self.bytes_len = id.bytes_len;
        self.count = id.count;
        self.utf16_count = id.utf16_count;
        self.ptr = id.ptr;
    }
}
impl Display for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())?;
        Ok(())
    }
}
impl Debug for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if f.alternate() {
            writeln!(f, "Ident {{")?;
            writeln!(f, "  str: {:#?}", self.as_str())?;
            writeln!(f, "  ptr: {:#?}", self.ptr)?;
            writeln!(f, "  len: {:#?}", self.bytes_len)?;
            writeln!(f, "  count: {:#?}", self.count)?;
            writeln!(f, "  utf16 count: {:#?}", self.utf16_count)?;
            write!(f, "}}")?;
            return Ok(());
        }
        write!(f, "Ident {{")?;
        write!(f, "str: {:?}, ", self.as_str())?;
        write!(f, "ptr: {:?}, ", self.ptr)?;
        write!(f, "len: {:?}, ", self.bytes_len)?;
        write!(f, "count: {:?}, ", self.count)?;
        write!(f, "utf16 count: {:?}, ", self.utf16_count)?;
        writeln!(f, "}}")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundVar {
    pub ident: Ident,
    pub ty: Option<DataType>,
    pub info: NodeDetails,
    pub r: Option<SymbolRef>,
}

impl BoundVar {
    pub fn new<'a>(ident: &'a str, ty: Option<DataType>, info: NodeDetails) -> Self {
        let ident = Ident::new(ident);
        Self {
            ident,
            ty,
            info,
            r: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolRef {
    pub id: u32,
    pub depth: usize,
}

impl SymbolRef {
    pub fn new(id: u32, depth: usize) -> Self {
        Self { id, depth }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Node {
    // ===References===
    DataType(DataType),
    // ===Literal===
    IntLit {
        v: i128,
        size: usize,
        ty: DataType,
        info: NodeDetails,
    },
    FloatLit {
        v: f64,
        size: usize,
        ty: DataType,
        info: NodeDetails,
    },
    BooleanLit {
        v: bool,
        info: NodeDetails,
    },
    Dynamic,
    // ===Expressions===
    IdentExpr {
        name: Ident,
        r: Option<SymbolRef>,
        ty: Option<DataType>,
        info: NodeDetails,
    },
    UnaryExpr {
        op: Operator,
        node: Box<Node>,
        kind: &'static str,
        ty: Option<DataType>,
        info: NodeDetails,
    }, // --IDENT
    BinaryExpr {
        op: Operator,
        left: Box<Node>,
        right: Box<Node>,
        kind: &'static str,
        ty: Option<DataType>,
        info: NodeDetails,
    }, // x + y | 5 < 2
    CallExpr {
        ident: Box<Node>,
        args: Vec<Box<Node>>,
        kind: &'static str,
        info: NodeDetails,
        r: Option<SymbolRef>,
    },
    // ===Statements===
    FunctionDecl {
        decl: BoundVar,
        params: Vec<BoundVar>,
        block: Box<Node>,
        kind: &'static str,
        info: NodeDetails,
    },
    LetDecl {
        decl: BoundVar,
        value: Box<Node>,
        kind: &'static str,
        info: NodeDetails,
    },
    AssignStmt {
        ident: Box<Node>,
        op: Operator,
        value: Box<Node>,
        info: NodeDetails,
        r: Option<SymbolRef>,
    },
    ConstDecl {
        decl: BoundVar,
        value: Box<Node>,
        kind: &'static str,
        info: NodeDetails,
    },
    ReturnExpr {
        node: Box<Node>,
        info: NodeDetails,
    },
    Block {
        statements: Vec<Box<Node>>,
        kind: &'static str,
        info: NodeDetails,
        depth: Option<usize>,
        is_body: bool,
    },
    Program {
        statements: Vec<Box<Node>>,
        kind: &'static str,
    },
    Error {
        err: ParserError,
    },
    Empty,
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::DataType(l0), Self::DataType(r0)) => l0 == r0,
            (
                Self::IntLit {
                    v: l_v,
                    size: l_size,
                    ..
                },
                Self::IntLit {
                    v: r_v,
                    size: r_size,
                    ..
                },
            ) => l_v == r_v && l_size == r_size,
            (
                Self::FloatLit {
                    v: l_v,
                    size: l_size,
                    ..
                },
                Self::FloatLit {
                    v: r_v,
                    size: r_size,
                    ..
                },
            ) => l_v == r_v && l_size == r_size,
            (Self::BooleanLit { v: l_v, .. }, Self::BooleanLit { v: r_v, .. }) => l_v == r_v,
            (
                Self::IdentExpr {
                    name: l_name,
                    r: l_r,
                    ty: l_ty,
                    ..
                },
                Self::IdentExpr {
                    name: r_name,
                    r: r_r,
                    ty: r_ty,
                    ..
                },
            ) => l_name == r_name && l_r == r_r && l_ty == r_ty,
            (
                Self::UnaryExpr {
                    op: l_op,
                    node: l_node,

                    ty: l_ty,
                    ..
                },
                Self::UnaryExpr {
                    op: r_op,
                    node: r_node,

                    ty: r_ty,
                    ..
                },
            ) => l_op == r_op && l_node == r_node && l_ty == r_ty,
            (
                Self::BinaryExpr {
                    op: l_op,
                    left: l_left,
                    right: l_right,

                    ty: l_ty,
                    ..
                },
                Self::BinaryExpr {
                    op: r_op,
                    left: r_left,
                    right: r_right,

                    ty: r_ty,
                    ..
                },
            ) => l_op == r_op && l_left == r_left && l_right == r_right && l_ty == r_ty,
            (
                Self::CallExpr {
                    ident: l_ident,
                    args: l_args,

                    r: l_r,
                    ..
                },
                Self::CallExpr {
                    ident: r_ident,
                    args: r_args,

                    r: r_r,
                    ..
                },
            ) => l_ident == r_ident && l_args == r_args && l_r == r_r,
            (
                Self::FunctionDecl {
                    decl: l_decl,
                    params: l_args,
                    ..
                },
                Self::FunctionDecl {
                    decl: r_decl,
                    params: r_args,
                    ..
                },
            ) => l_decl == r_decl && l_args == r_args,
            (
                Self::LetDecl {
                    decl: l_decl,
                    value: l_value,
                    ..
                },
                Self::LetDecl {
                    decl: r_decl,
                    value: r_value,
                    ..
                },
            ) => l_decl.ident == r_decl.ident && l_decl.ty == r_decl.ty && l_value == r_value,
            (
                Self::AssignStmt {
                    ident: l_ident,
                    op: l_op,
                    value: l_value,
                    r: l_r,
                    ..
                },
                Self::AssignStmt {
                    ident: r_ident,
                    op: r_op,
                    value: r_value,
                    r: r_r,
                    ..
                },
            ) => l_ident == r_ident && l_op == r_op && l_value == r_value && l_r == r_r,
            (
                Self::ConstDecl {
                    decl: l_decl,
                    value: l_value,
                    ..
                },
                Self::ConstDecl {
                    decl: r_decl,
                    value: r_value,
                    ..
                },
            ) => l_decl.ident == r_decl.ident && l_decl.ty == r_decl.ty && l_value == r_value,
            (Self::ReturnExpr { node: l_node, .. }, Self::ReturnExpr { node: r_node, .. }) => {
                l_node == r_node
            }
            (
                Self::Block {
                    statements: l_statements,

                    depth: l_depth,
                    is_body: l_is_body,
                    ..
                },
                Self::Block {
                    statements: r_statements,

                    depth: r_depth,
                    is_body: r_is_body,
                    ..
                },
            ) => l_statements == r_statements && l_depth == r_depth && l_is_body == r_is_body,
            (
                Self::Program {
                    statements: l_statements,
                    ..
                },
                Self::Program {
                    statements: r_statements,
                    ..
                },
            ) => l_statements == r_statements,
            _ => core::mem::discriminant(self) == core::mem::discriminant(other),
        }
    }
}

impl Node {
    pub fn info(token: &Token) -> NodeDetails {
        let start = Span::new(token.col, token.line);
        let mut end = start.clone();
        end.col += token.pointer.encode_utf16().count();
        NodeDetails {
            range: Range::new(start, end),
            kind: token.kind,
            ptr: token.pointer.as_ptr(),
        }
    }
    pub fn inf(&self) -> Option<NodeDetails> {
        match self {
            Node::IntLit { info, .. } => Some(*info),
            Node::FloatLit { info, .. } => Some(*info),
            Node::BooleanLit { info, .. } => Some(*info),
            Node::IdentExpr { info, .. } => Some(*info),
            Node::UnaryExpr { info, .. } => Some(*info),
            Node::BinaryExpr { info, .. } => Some(*info),
            Node::CallExpr { info, .. } => Some(*info),
            Node::LetDecl { info, .. } => Some(*info),
            Node::AssignStmt { info, .. } => Some(*info),
            Node::ConstDecl { info, .. } => Some(*info),
            Node::ReturnExpr { info, .. } => Some(*info),
            Node::Block { info, .. } => Some(*info),
            _ => None,
        }
    }

    pub fn get_range(&mut self) -> Option<&mut Range> {
        match self {
            Node::IntLit { info, .. }
            | Node::FloatLit { info, .. }
            | Node::BooleanLit { info, .. }
            | Node::IdentExpr { info, .. }
            | Node::UnaryExpr { info, .. }
            | Node::BinaryExpr { info, .. }
            | Node::CallExpr { info, .. }
            | Node::FunctionDecl { info, .. }
            | Node::LetDecl { info, .. }
            | Node::AssignStmt { info, .. }
            | Node::ConstDecl { info, .. }
            | Node::ReturnExpr { info, .. }
            | Node::Block { info, .. } => Some(&mut info.range),
            Node::Error { err } => Some(&mut err.range),
            _ => None,
        }
    }
}

unsafe impl Send for Node {}
unsafe impl Sync for Node {}
