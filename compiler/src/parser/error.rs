use std::fmt::{Debug, Pointer};

#[derive(Clone, Copy)]
pub struct Span {
    pub col: usize,
    pub row: usize,
}

impl Span {
    pub fn new(col: usize, row: usize) -> Self {
        Self { col, row }
    }
}

impl Debug for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.row, self.col);
        Ok(())
    }
}

#[derive(Clone)]
pub struct ParserError<'a> {
    message: String,
    start: Span,
    end: Option<Span>,
    pub pointer: &'a str,
}

impl<'a> ParserError<'a> {
    pub fn new(message: String, start: Span, pointer: &'a str) -> Self {
        Self {
            message,
            start,
            end: None,
            pointer,
        }
    }
    pub fn new_end(message: String, start: Span, end: Span, pointer: &'a str) -> Self {
        Self {
            message,
            start,
            end: Some(end),
            pointer,
        }
    }
    pub fn from_dt_error(err: DataTypeError) -> Self {
        let bytes = unsafe { core::slice::from_raw_parts(err.pointer, err.size) };
        let ptr = unsafe { core::str::from_utf8_unchecked(bytes) };
        Self {
            message: err.message.to_string(),
            start: err.start,
            end: Some(err.end),
            pointer: ptr,
        }
    }
    pub fn len(&self) -> usize {
        self.pointer.encode_utf16().count()
    }
    pub fn message(&self) -> String {
        self.message.clone()
    }
    pub fn end(&self) -> Option<Span> {
        self.end.clone()
    }
    pub fn start(&self) -> Span {
        self.start.clone()
    }
}

impl Debug for ParserError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{} \"{}\"", self.message, self.pointer)
    }
}

#[derive(Clone, Copy)]
pub struct DataTypeError {
    message: &'static str,
    start: Span,
    end: Span,
    pointer: *const u8,
    size: usize,
}
impl DataTypeError {
    pub fn new<'a>(message: &'static str, start: Span, end: Span, pointer: &'a str) -> Self {
        let size = size_of_val(pointer);
        let pointer = pointer.as_ptr();
        Self {
            message,
            start,
            end,
            pointer,
            size,
        }
    }
    pub fn from_parser_error(err: ParserError) -> Self {
        let message: &'static str = Box::leak(err.message.into_boxed_str());
        let size = size_of_val(err.pointer);
        let pointer = err.pointer.as_ptr();
        Self {
            message,
            start: err.start,
            end: err.end.unwrap(),
            pointer,
            size,
        }
    }
}

impl PartialEq for DataTypeError {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for DataTypeError {}

impl Debug for DataTypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "{:?}->{:?} <- Error: {}",
            self.start, self.end, &self.message
        );
        Ok(())
    }
}
