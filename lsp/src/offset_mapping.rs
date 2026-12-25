use zc::parser::{
    error::{Range, Span},
    node::{Node, SymbolRef},
};

pub fn check_offset_to_node(ast: &Box<Node>, line: usize, col: usize) -> Option<SymbolRef> {
    match &**ast {
        Node::IdentExpr { r, info, name, .. } => {
            let Range {
                start: Span { col: _col, row },
                ..
            } = info.range();
            if row == line && (_col..(_col + name.len())).contains(&col) {
                return r.clone();
            }
            None
        }
        Node::UnaryExpr { node, .. } => check_offset_to_node(node, line, col),
        Node::BinaryExpr { left, right, .. } => {
            if let Some(n) = check_offset_to_node(left, line, col) {
                return Some(n);
            } else {
                check_offset_to_node(right, line, col)
            }
        }
        Node::CallExpr { args, r, ident, .. } => {
            if let Node::IdentExpr { name, info, .. } = &**ident {
                let Range {
                    start: Span { col: _col, row },
                    ..
                } = info.range();
                if row == line && (_col..(_col + name.len())).contains(&col) {
                    return r.clone();
                }
            }
            for arg in args {
                if let Some(n) = check_offset_to_node(arg, line, col) {
                    return Some(n);
                }
            }
            None
        }
        Node::FunctionDecl {
            decl,
            params,
            block,
            ..
        } => {
            let Range {
                start: Span { col: _col, row },
                ..
            } = decl.info.range();
            if row == line && (_col..(_col + decl.ident.len())).contains(&col) {
                return decl.r;
            }
            for param in params {
                let Range {
                    start: Span { col: _col, row },
                    ..
                } = param.info.range();
                if row == line && (_col..(_col + param.ident.len())).contains(&col) {
                    return param.r;
                }
            }
            check_offset_to_node(block, line, col)
        }
        Node::LetDecl { decl, value, .. } | Node::ConstDecl { decl, value, .. } => {
            let Range {
                start: Span { col: _col, row },
                ..
            } = decl.info.range();
            if row == line && (_col..(_col + decl.ident.len())).contains(&col) {
                return decl.r;
            }
            check_offset_to_node(value, line, col)
        }
        Node::AssignStmt {
            ident, value, r, ..
        } => {
            if let Some(_) = check_offset_to_node(ident, line, col) {
                return r.clone();
            }
            check_offset_to_node(value, line, col)
        }
        Node::ReturnExpr { node, .. } => check_offset_to_node(node, line, col),
        Node::Block { statements, .. } | Node::Program { statements, .. } => {
            for stmt in statements {
                if let Some(n) = check_offset_to_node(stmt, line, col) {
                    return Some(n);
                }
            }
            None
        }
        _ => None,
    }
}
