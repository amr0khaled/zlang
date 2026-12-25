use crate::parser::{
    error::{ParserError, Range, Span},
    node::Ident,
};

#[derive(Debug, Clone)]
pub struct SemaError {
    pub message: String,
    pub range: Range,
    pub ptr: *const u8,
}

impl SemaError {
    pub fn new(message: String, range: Range, ptr: *const u8) -> Self {
        Self {
            message,
            range,
            ptr,
        }
    }
    pub fn new_span(message: String, start: Span, end: Span, ptr: *const u8) -> Self {
        Self {
            message,
            range: Range::new(start, end),
            ptr,
        }
    }
    pub fn from_parse(err: &mut ParserError) -> Self {
        Self {
            message: err.message(),
            range: err.range,
            ptr: err.pointer.as_ptr(),
        }
    }
}

unsafe impl Send for SemaError {}
unsafe impl Sync for SemaError {}
