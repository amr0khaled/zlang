#[derive(Debug, Clone)]
pub struct Span {
    col: usize,
    row: usize,
}

#[derive(Debug, Clone)]
pub struct ParserError {
    message: String,
    start: Span,
    end: Span,
}

impl ParserError {
    pub fn new(message: String, start: Span, end: Span) -> Self {
        Self {
            message,
            start,
            end,
        }
    }
    pub fn len(snippet: String) -> usize {
        snippet.encode_utf16().count()
    }
}
