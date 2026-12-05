use zc::lexer::types::TokenType;

fn is_operator(kind: &TokenType) -> bool {
    match kind {
        TokenType::Plus
        | TokenType::Minus
        | TokenType::Multiply
        | TokenType::Power
        | TokenType::Divide
        | TokenType::Modolus
        | TokenType::And
        | TokenType::Or
        | TokenType::Not
        | TokenType::BinaryAnd
        | TokenType::BinaryOr
        | TokenType::BinaryXor
        | TokenType::Equality
        | TokenType::NotEquality
        | TokenType::GreaterThan
        | TokenType::LesserThan
        | TokenType::GreaterThanOrEqual
        | TokenType::LesserThanOrEqual
        | TokenType::AssignNew
        | TokenType::AssignPlus
        | TokenType::AssignMinus
        | TokenType::AssignMultiply
        | TokenType::AssignPower
        | TokenType::AssignAnd
        | TokenType::AssignOr
        | TokenType::AssignDivide
        | TokenType::AssignModolus
        | TokenType::AssignBinaryAnd
        | TokenType::AssignBinaryOr
        | TokenType::AssignBinaryXor
        | TokenType::Increment
        | TokenType::Decrement
        | TokenType::Assign => true,
        _ => false,
    }
}
fn is_keyword(kind: &TokenType) -> bool {
    match kind {
        TokenType::Let
        | TokenType::Const
        | TokenType::Function
        | TokenType::Return
        | TokenType::As
        | TokenType::BoolLiteral => true,
        _ => false,
    }
}

fn is_type(kind: &TokenType) -> bool {
    match kind {
        TokenType::U8
        | TokenType::U16
        | TokenType::U32
        | TokenType::U64
        | TokenType::I8
        | TokenType::I16
        | TokenType::I32
        | TokenType::I64
        | TokenType::F32
        | TokenType::F64
        | TokenType::Bool => true,
        _ => false,
    }
}

pub fn map_token_type(kind: &TokenType) -> Option<u32> {
    // Adjust variants to match your TokenType enum
    match kind {
        n if is_keyword(n) => Some(0),
        TokenType::IntLiteral | TokenType::FloatLiteral => Some(1),
        n if is_type(n) => Some(6),
        // TokenType::String => Some(2),
        n if is_operator(n) => Some(3),
        TokenType::Ident => Some(4),
        _ => None, // Skip EOF, whitespace, or punctuation you don't want colored
    }
}
