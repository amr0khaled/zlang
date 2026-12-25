use std::fmt::Debug;

use crate::parser::node::Ident;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub start: Span,
    pub end: Span,
}

impl Range {
    pub fn new(start: Span, end: Span) -> Self {
        Self { start, end }
    }
    pub fn empty() -> Self {
        let span = Span::new(0, 0);
        Self {
            start: span,
            end: span,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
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
        write!(f, "{}:{}", self.row, self.col)?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct ParserError {
    message: String,
    pub range: Range,
    pub pointer: Ident,
}

impl ParserError {
    pub fn new<'a>(message: String, range: Range, pointer: &'a str) -> Self {
        let pointer = Ident::new(pointer);
        Self {
            message,
            range,
            pointer,
        }
    }
    pub fn new_end<'a>(message: String, range: Range, pointer: &'a str) -> Self {
        let pointer = Ident::new(pointer);
        Self {
            message,
            range,
            pointer,
        }
    }
    pub fn from_dt_error(err: DataTypeError) -> Self {
        Self {
            message: err.message.to_string(),
            range: err.range,
            pointer: err.pointer,
        }
    }
    pub fn len(&self) -> usize {
        self.pointer.utf16_count()
    }
    pub fn message(&self) -> String {
        self.message.clone()
    }
    pub fn range(&self) -> Range {
        self.range.clone()
    }
}

impl Debug for ParserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{} \"{}\"", self.message, self.pointer)
    }
}

#[derive(Clone, Copy)]
pub struct DataTypeError {
    message: &'static str,
    range: Range,
    pointer: Ident,
}
impl DataTypeError {
    pub fn new<'a>(message: &'static str, range: Range, pointer: &'a str) -> Self {
        let pointer = Ident::new(pointer);
        Self {
            message,
            range,
            pointer,
        }
    }
    pub fn from_parser_error(err: ParserError) -> Self {
        let message: &'static str = Box::leak(err.message.into_boxed_str());
        Self {
            message,
            range: err.range,
            pointer: err.pointer,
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
            self.range.start, self.range.end, &self.message
        );
        Ok(())
    }
}
