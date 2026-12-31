pub mod bin {
    use crate::{ir::types::IrTy, mir::types::structs::BinOp};

    pub fn op_to_str(op: &BinOp, ty: &IrTy) -> Option<String> {
        if ty.is_void() {
            return None;
        }
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Power | BinOp::Div | BinOp::Mod => {
                arthmatic(op, ty)
            }
            BinOp::BiAnd | BinOp::BiOr | BinOp::BiXor => logical(op, ty),
            BinOp::Equality
            | BinOp::NotEquality
            | BinOp::GreaterThan
            | BinOp::LesserThan
            | BinOp::GreaterThanOrEqual
            | BinOp::LesserThanOrEqual => cmp(op, ty),
        }
    }

    fn arthmatic(op: &BinOp, ty: &IrTy) -> Option<String> {
        let res = String::from(match op {
            BinOp::Add => {
                if ty.is_float() {
                    "fadd"
                } else {
                    "add"
                }
            }
            BinOp::Sub => {
                if ty.is_float() {
                    "fsub"
                } else {
                    "sub"
                }
            }
            BinOp::Mul => {
                if ty.is_float() {
                    "fmul"
                } else {
                    "mul"
                }
            }
            BinOp::Power => {
                if ty.is_float() {
                    "fpower"
                } else {
                    "power"
                }
            }
            BinOp::Div => {
                if ty.is_float() {
                    "fdiv"
                } else if ty.is_unsigned() {
                    "udiv"
                } else {
                    "sdiv"
                }
            }
            BinOp::Mod => {
                if ty.is_float() {
                    "frem"
                } else if ty.is_unsigned() {
                    "urem"
                } else {
                    "srem"
                }
            }
            _ => return None,
        });
        Some(res)
    }
    fn logical(op: &BinOp, _ty: &IrTy) -> Option<String> {
        let res = String::from(match op {
            BinOp::BiAnd => "add",
            BinOp::BiOr => "or",
            BinOp::BiXor => "xor",
            _ => return None,
        });
        Some(res)
    }
    // WARNING: if the result is reversed for '<' or '>' then flip it in lexer
    fn cmp(op: &BinOp, ty: &IrTy) -> Option<String> {
        let mut line = String::from(if ty.is_float() { "fcmp " } else { "icmp " });
        if ty.is_float() {
            line.push_str(match op {
                BinOp::Equality => "oeq",
                BinOp::NotEquality => "une",
                BinOp::GreaterThan => "ogt",
                BinOp::LesserThan => "olt",
                BinOp::GreaterThanOrEqual => "oge",
                BinOp::LesserThanOrEqual => "ole",
                _ => return None,
            });
        } else {
            line.push_str(match op {
                BinOp::Equality => "eq",
                BinOp::NotEquality => "ne",
                BinOp::GreaterThan => {
                    if ty.is_unsigned() {
                        "ugt"
                    } else {
                        "sgt"
                    }
                }
                BinOp::LesserThan => {
                    if ty.is_unsigned() {
                        "ult"
                    } else {
                        "slt"
                    }
                }
                BinOp::GreaterThanOrEqual => {
                    if ty.is_unsigned() {
                        "uge"
                    } else {
                        "sge"
                    }
                }
                BinOp::LesserThanOrEqual => {
                    if ty.is_unsigned() {
                        "ule"
                    } else {
                        "sle"
                    }
                }
                _ => return None,
            });
        }
        Some(line)
    }
}

pub mod un {
    use crate::{ir::types::IrTy, mir::types::structs::UnOp};

    pub fn op_to_str(op: &UnOp, ty: &IrTy) -> Option<String> {
        if ty.is_void() {
            return None;
        }
        match op {
            UnOp::Not => not(op, ty),
            _ => None,
        }
    }
    fn not(_op: &UnOp, ty: &IrTy) -> Option<String> {
        let res = String::from(match ty {
            IrTy::U8
            | IrTy::I8
            | IrTy::U16
            | IrTy::I16
            | IrTy::U32
            | IrTy::I32
            | IrTy::U64
            | IrTy::I64
            | IrTy::Bool => "xor",
            _ => return None,
        });
        Some(res)
    }
}
