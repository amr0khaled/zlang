use core::panic;
use std::vec;

use crate::{
    lexer::{
        Token, Tokenizer,
        types::TokenType::{self, SemiColon},
    },
    parser::{
        dt::DataType,
        error::{DataTypeError, ParserError, Span},
        node::{BoundVar, Node, NodeDetails},
        ops::{Operator, get_pred},
    },
};
pub mod dt;
pub mod error;
pub mod node;
pub mod ops;

macro_rules! expect {
    ($current:ident, &[ $( $item:expr ),* $(,)? ] $(,)?) => {{
        let expected: &[_] = &[ $( $item ),* ];
        expected.iter().find(|item| **item == $current)
    }};
    ($self:ident, $patt:pat $(if $guard:expr)? $(,)?) => {{
        let got = $self.next();
        let line = got.line;
        let kind = got.kind;
        match kind {
            $patt $(if $guard)? => (Some(got), None),
            d => (None, Some(syntax_error!(got, format!("Line {}: Syntax Error: Expected {:#?}, but got {:#?}", line, stringify!($patt), d))))
        }
    }};
    ($self:ident, $fn:path) => {
        let got = $self.next();
        match got.kind {
            x if $fn(x) => got,
            _ => panic!("Syntax Error: Expected {:#?}, but got {:?}", stringify!($patt), got)
        }
    };
}

pub struct TokenStream<'a> {
    tokenizer: Tokenizer<'a>,
    peeked: Option<Token<'a>>,
}
impl<'a> TokenStream<'a> {
    pub fn new(buf: &'a str) -> Self {
        Self {
            tokenizer: Tokenizer::new(buf),
            peeked: None,
        }
    }
    pub fn peek(&mut self) -> &Token<'a> {
        if self.peeked.is_none() {
            self.peeked = Some(self.tokenizer.next_token())
        }
        self.peeked.as_ref().unwrap()
    }
    pub fn next(&mut self) -> Token<'a> {
        match self.peeked.take() {
            Some(e) => e,
            None => self.tokenizer.next_token(),
        }
    }
}

pub struct Parser<'a> {
    stream: TokenStream<'a>,
}

impl<'a> Parser<'a> {
    pub fn new(buffer: &'a str) -> Self {
        Self {
            stream: TokenStream::new(buffer),
        }
    }
    pub fn expect_one_of(&mut self, expected: &[TokenType]) -> Option<Token<'a>> {
        let current = self.peek();

        if expected.iter().any(|&candidate| candidate == current.kind) {
            return Some(self.next());
        }
        None
    }
    pub fn expect_fn_or<F: Fn(TokenType) -> bool>(&mut self, fun: F, ty: TokenType) -> Token<'a> {
        let got = self.next();
        if fun(got.kind) || ty == got.kind {
            got
        } else {
            panic!(
                "Syntax Error: Expected values of function, but got {:?}",
                got
            );
        }
    }
    pub fn parse(&mut self) -> Node<'a> {
        let mut stmts: Vec<Box<Node<'a>>> = vec![];
        while self.peek().kind != TokenType::EOF {
            let (stmt, _, _) = self.parse_statement();
            if !matches!(stmt, Node::Empty) {
                if matches!(stmt, Node::Error { .. }) {
                    self.next();
                }
                stmts.push(Box::new(stmt));
            }
        }
        Node::Program {
            statements: stmts,
            kind: "ProgramNode",
        }
    }
    pub fn parse_statement(&mut self) -> (Node<'a>, TokenType, Option<NodeDetails>) {
        let stmt = match self.peek().kind {
            // ##### KEYWORDS
            TokenType::Let => self.parse_let(),
            TokenType::Const => self.parse_const(),
            TokenType::Function => self.parse_func(),
            TokenType::Return => self.parse_return(),
            // ##### EXPRESSIONS
            TokenType::Ident => self.parse_expr_ident(None),
            TokenType::OpenBracket => self.parse_block(),
            TokenType::OpenParenthese
            | TokenType::IntLiteral
            | TokenType::FloatLiteral
            | TokenType::BoolLiteral => self.parse_expr(),
            x if is_unary_operator(x) => self.parse_expr(),
            TokenType::EOL | TokenType::SemiColon => {
                self.next();
                Node::Empty
            }
            tt => {
                let t = self.peek();
                syntax_error!(t, format!("Unexpected token '{:?}'", tt))
            }
        };
        if let Node::Error { .. } = stmt {
            dprintln!("SS");
            return (stmt, self.peek().kind, None);
        }
        let mut _info = None;
        let needs_terminator = !matches!(
            stmt,
            Node::FunctionDecl { .. } | Node::Block { .. } | Node::Empty
        );
        let t = self.peek();
        let term = if !needs_terminator {
            _info = Some(Node::info(t));
            TokenType::EOL
        } else if t.kind == TokenType::CloseBracket {
            _info = Some(Node::info(t));
            TokenType::CloseBracket
        } else {
            // dprintln!("WHAT?: {:?}", self.peek().kind);
            _info = Some(Node::info(t));
            let k = t.kind;
            let tok = expect!(k, &[TokenType::EOL, TokenType::SemiColon, TokenType::EOF]);
            if tok.is_none() {
                return (
                    syntax_error!(t, format!("Expected a terminator found '{:?}'", t.kind)),
                    TokenType::EOF,
                    None,
                );
            }
            tok.unwrap().clone()
        };
        (stmt, term, _info)
    }
    fn parse_let(&mut self) -> Node<'a> {
        // format!("Line {}: Syntax Error: Expected {:#?}, but got {:#?}", got.line, stringify!($patt), d)
        let (tok, _) = expect!(self, TokenType::Let);
        let info = Node::info(&tok.unwrap());
        let (bound_op, is_error) = self.parse_ident();
        if is_error.is_some() {
            return is_error.unwrap();
        }
        let mut bound = bound_op.unwrap();
        let mut ty = None;
        if self.peek().kind == TokenType::Colon {
            let _ty = self.parse_definition();
            if let DataType::Error(err) = _ty {
                let err = ParserError::from_dt_error(err);
                return Node::Error { err };
            }
            ty = Some(_ty);
        }
        bound.ty = ty;
        let value;
        if self.peek().kind == TokenType::Assign {
            self.next();
            value = self.parse_expr();
            if let Node::Error { .. } = value {
                return value;
            }
        } else {
            value = Node::Empty;
        }
        Node::LetDecl {
            decl: bound,
            value: Box::new(value),
            kind: "LetDecl",
            info,
        }
    }
    fn parse_const(&mut self) -> Node<'a> {
        // TODO: Add condition to consume static here
        //let mut is_static = false;
        //if self.peek().kind == TokenType::Static {
        //    tok = expect!(self, TokenType::Static);
        //}
        //
        let (tok, _) = expect!(self, TokenType::Const);
        let info = Node::info(&tok.unwrap());
        let (bound_op, is_error) = self.parse_ident();
        if is_error.is_some() {
            return is_error.unwrap();
        }
        let mut bound = bound_op.unwrap();
        let ty = self.parse_definition();
        if let DataType::Error(err) = ty {
            let err = ParserError::from_dt_error(err);
            return Node::Error { err };
        }
        bound.ty = Some(ty);
        let (_, is_error) = expect!(self, TokenType::Assign);
        if is_error.is_some() {
            return is_error.unwrap();
        }
        let value = self.parse_expr();
        if let Node::Error { .. } = value {
            return value;
        }
        Node::ConstDecl {
            decl: bound,
            value: Box::new(value),
            kind: "ConstDecl",
            info,
        }
    }
    fn parse_func(&mut self) -> Node<'a> {
        let (tok, _) = expect!(self, TokenType::Function);
        let info = Node::info(&tok.unwrap());
        let (bound_op, is_error) = self.parse_ident();
        if is_error.is_some() {
            return is_error.unwrap();
        }

        let mut bound = bound_op.unwrap();
        let mut return_ty = None;
        if self.peek().kind == TokenType::Colon {
            let ty = self.parse_definition();
            if let DataType::Error(err) = ty {
                let err = ParserError::from_dt_error(err);
                return Node::Error { err };
            }
            return_ty = Some(ty);
        }
        bound.ty = return_ty;
        let (_, is_error) = expect!(self, TokenType::OpenParenthese);
        if is_error.is_some() {
            return is_error.unwrap();
        }
        let (params, is_error) = self.parse_params();
        if is_error.is_some() {
            return is_error.unwrap();
        }
        // dprintln!("PEEK BLOCK: {:?}", self.peek().kind);
        let mut block = self.parse_block();
        if let Node::Block { is_body, .. } = &mut block {
            *is_body = true
        }
        Node::FunctionDecl {
            decl: bound,
            kind: "FunctionDecl",
            params,
            block: Box::new(block),
            info,
        }
    }
    fn parse_params(&mut self) -> (Vec<BoundVar<'a>>, Option<Node<'a>>) {
        let mut params: Vec<BoundVar<'a>> = vec![];
        while self.peek().kind != TokenType::CloseParenthese {
            if self.peek().kind == TokenType::EOF {
                let tok = self.peek();
                return (vec![], Some(syntax_error!(tok, "Unclosed parameter list")));
            }
            let (ident_op, is_error) = self.parse_ident();
            if is_error.is_some() {
                return (vec![], is_error);
            }
            let mut ident = ident_op.unwrap();
            let ty = self.parse_definition();
            if is_error.is_some() {
                return (vec![], is_error);
            }
            ident.ty = Some(ty);
            params.push(ident);
            match self.peek().kind {
                TokenType::Comma => {
                    self.next();
                }
                x if x == TokenType::CloseParenthese => {}

                _ => {
                    let tok = self.next();
                    let k = tok.kind;
                    return (
                        vec![],
                        Some(syntax_error!(tok, format!("Unexpected '{:?}'", k))),
                    );
                }
            };
        }
        self.next();
        return (params, None);
    }
    fn parse_args(&mut self) -> (Vec<Box<Node<'a>>>, Option<Node<'a>>) {
        let mut args: Vec<Box<Node<'a>>> = vec![];
        while self.peek().kind != TokenType::CloseParenthese {
            if self.peek().kind == TokenType::EOF {
                let t = self.peek();
                return (vec![], Some(syntax_error!(t, "Unclosed argument list")));
            }
            let arg = self.parse_expr();
            if let Node::Error { .. } = arg {
                return (vec![], Some(arg));
            }
            args.push(Box::new(arg));
            match self.peek().kind {
                TokenType::Comma => {
                    self.next();
                }
                x if x == TokenType::CloseParenthese => {}
                _ => {
                    let tok = self.next();
                    let k = tok.kind;
                    // if x == TokenType::Colon {
                    //     syntax_error!(info, "Unexpected 'Colon', this argument cannot be casted");
                    // }
                    return (
                        vec![],
                        Some(syntax_error!(tok, format!("Unexpected '{:?}'", k))),
                    );
                }
            };
        }
        self.next();
        (args, None)
    }
    fn parse_block(&mut self) -> Node<'a> {
        self.next();
        let mut stmts = vec![];
        let info = Node::info(self.peek());
        while self.peek().kind != TokenType::CloseBracket {
            while self.peek().kind == TokenType::EOL {
                self.next();
            }
            if self.peek().kind == TokenType::CloseBracket {
                break;
            }
            let (stmt, end, _info) = self.parse_statement();
            if matches!(stmt, Node::Error { .. }) {
                return stmt;
            }
            if stmt != Node::Empty {
                if end != TokenType::SemiColon && self.peek().kind == TokenType::CloseBracket {
                    stmts.push(Box::new(Node::ReturnExpr {
                        node: Box::new(stmt),
                        info: _info.unwrap(),
                    }));
                } else {
                    stmts.push(Box::new(stmt));
                }
            }
        }
        let (_, is_error) = expect!(self, TokenType::CloseBracket);
        if is_error.is_some() {
            return is_error.unwrap();
        }
        Node::Block {
            statements: stmts,
            kind: "BlockScope",
            info,
            depth: None,
            is_body: false,
        }
    }
    fn parse_return(&mut self) -> Node<'a> {
        let tok = self.next();
        let info = Node::info(&tok);
        if self.peek().kind == SemiColon {
            return syntax_error!(tok, "Unexpected token, Return shall have a expression");
        }
        let expr = self.parse_expr();
        Node::ReturnExpr {
            node: Box::new(expr),
            info,
        }
    }
    fn parse_definition(&mut self) -> DataType {
        expect!(self, TokenType::Colon);
        if !is_datatype(self.peek().kind) {
            let tok = self.next();
            let k = tok.kind.clone();
            let msg = Box::leak(format!("Expected DataType not '{:?}'", k).into_boxed_str());
            let start = Span::new(tok.col, tok.line);
            let end = Span::new(tok.col + tok.pointer.encode_utf16().count(), tok.line);
            return DataType::Error(DataTypeError::new(msg, start, end, tok.pointer));
        }
        let ty = DataType::from_token(self.next().kind);
        ty
    }
    fn parse_as(&mut self) -> (DataType, Option<Node<'a>>) {
        expect!(self, TokenType::As);
        let k = self.peek().kind;
        if !is_datatype(k) {
            let tok = self.next();
            return (
                DataType::Void,
                Some(syntax_error!(
                    tok,
                    format!("Expected DataType not '{:?}'", k)
                )),
            );
        }
        let ty = DataType::from_token(self.next().kind);
        (ty, None)
    }
    fn parse_ident(&mut self) -> (Option<BoundVar<'a>>, Option<Node<'a>>) {
        let (tok_op, is_error) = expect!(self, TokenType::Ident);
        if is_error.is_some() {
            return (None, is_error);
        }
        let tok = tok_op.unwrap();
        let info = Node::info(&tok);
        (Some(BoundVar::new(tok.pointer, None, info)), None)
    }
    fn parse_expr_ident(&mut self, mut ident_expr: Option<Node<'a>>) -> Node<'a> {
        if ident_expr.is_none() {
            let (ident_op, is_error) = self.parse_ident();
            if is_error.is_some() {
                return is_error.unwrap();
            }
            let ident = ident_op.unwrap();
            ident_expr = Some(Node::IdentExpr {
                name: ident.ident,
                r: None,
                ty: None,
                info: ident.info,
            });
        }
        match self.peek().kind {
            TokenType::OpenParenthese => {
                let (token, _) = expect!(self, TokenType::OpenParenthese);
                let info = Node::info(&token.unwrap());
                let (args, is_error) = self.parse_args();
                if is_error.is_some() {
                    return is_error.unwrap();
                }
                Node::CallExpr {
                    ident: Box::new(ident_expr.unwrap()),
                    args,
                    kind: "CallExpr",
                    r: None,
                    info,
                }
            }
            x if is_operator(x) => self.parse_expr_from(ident_expr),
            TokenType::SemiColon => ident_expr.unwrap(),

            TokenType::EOL => {
                self.next();
                ident_expr.unwrap()
            }
            x => {
                let msg = format!("Unexpected token '{:?}'", x);
                syntax_error!(self.peek(), msg)
            }
        }
    }
    fn parse_expr(&mut self) -> Node<'a> {
        self.parse_expr_from(None)
    }
    fn parse_expr_from(&mut self, lhs: Option<Node<'a>>) -> Node<'a> {
        let mut ops: Vec<Token<'a>> = vec![];
        let mut nodes: Vec<Node> = vec![];
        let mut is_ident = false;
        if let Some(lhs) = lhs {
            nodes.push(lhs);
        }
        loop {
            match self.peek().kind {
                TokenType::Ident
                | TokenType::IntLiteral
                | TokenType::FloatLiteral
                | TokenType::BoolLiteral => {
                    if nodes.last().is_some() && ops.last().is_none() {
                        let tok = self.peek();
                        syntax_error!(tok, format!("Expected operator, got '{:?}'", tok.kind));
                    }
                    if self.peek().kind == TokenType::Ident {
                        is_ident = true;
                    }
                    let node = self.parse_primary();
                    nodes.push(node)
                }
                x if is_operator(x) => {
                    let tok = self.next();
                    if is_unary_operator(x) {
                        let info = Node::info(&tok);
                        let node;
                        let op;
                        if nodes.last().is_none() {
                            // is a prefix
                            op = match tok.kind {
                                TokenType::Increment => Operator::PreIncrement,
                                TokenType::Decrement => Operator::PreDecrement,
                                TokenType::Not => Operator::Not,
                                _ => {
                                    return syntax_error!(
                                        tok,
                                        format!("Expected unary opreator got '{:?}'", x)
                                    );
                                }
                            };
                            node = Box::new(self.parse_expr());
                        } else {
                            // is a postfix
                            op = match tok.kind {
                                TokenType::Increment => Operator::PostIncrement,
                                TokenType::Decrement => Operator::PostDecrement,
                                _ => {
                                    return syntax_error!(
                                        tok,
                                        format!("Expected unary opreator got '{:?}'", x)
                                    );
                                }
                            };
                            node = Box::new(nodes.pop().unwrap());
                        }
                        nodes.push(Node::UnaryExpr {
                            op,
                            node,
                            kind: "UnaryExpr",
                            ty: None,
                            info,
                        });
                    } else {
                        let op = Operator::from_token(tok.kind).unwrap();
                        while let Some(top) = ops.last() {
                            if get_pred(top.kind) < get_pred(tok.kind) {
                                break;
                            }
                            let info = Node::info(top);

                            let right = if let Some(node) = nodes.pop() {
                                Box::new(node)
                            } else {
                                let op_tok = &tok;
                                let end = Span::new(op_tok.col, op_tok.line);
                                let next_tok = self.peek();
                                let start = Span::new(next_tok.col, next_tok.line);
                                Box::new(Node::Error {
                                    err: ParserError::new_end(
                                        format!("Cannot parse expression"),
                                        start,
                                        end,
                                        op_tok.pointer,
                                    ),
                                })
                            };
                            let left = if let Some(node) = nodes.pop() {
                                Box::new(node)
                            } else {
                                let op_tok = top;
                                let end = Span::new(op_tok.col, op_tok.line);
                                let next_tok = self.peek();
                                let start = Span::new(next_tok.col, next_tok.line);
                                Box::new(Node::Error {
                                    err: ParserError::new_end(
                                        format!("Cannot parse expression"),
                                        start,
                                        end,
                                        op_tok.pointer,
                                    ),
                                })
                            };
                            let node;
                            if is_assign_operator(top.kind) {
                                node = Node::AssignStmt {
                                    ident: left,
                                    op,
                                    value: right,
                                    info,
                                    r: None,
                                }
                            } else {
                                node = Node::BinaryExpr {
                                    op,
                                    left,
                                    right,
                                    kind: "BinaryExpr",
                                    ty: None,
                                    info,
                                }
                            }
                            nodes.push(node);
                        }
                        ops.push(tok);
                    }
                }
                TokenType::OpenBracket => {
                    let inner = self.parse_block();
                    if matches!(inner, Node::Error { .. }) {
                        return inner;
                    }
                    nodes.push(inner);
                }
                TokenType::OpenParenthese => {
                    if is_ident {
                        is_ident = false;
                        let ident = nodes.pop();
                        let expr = self.parse_expr_ident(ident);
                        if matches!(expr, Node::Error { .. }) {
                            return expr;
                        }
                        nodes.push(expr);
                    } else {
                        let inner = self.parse_expr();
                        if matches!(inner, Node::Error { .. }) {
                            return inner;
                        }
                        let (_, is_error) = expect!(self, TokenType::CloseParenthese);
                        if is_error.is_some() {
                            return is_error.unwrap();
                        }
                        nodes.push(inner);
                    }
                }
                TokenType::EOL => {
                    self.next();
                }
                _ => {
                    // dprintln!("BREAKING ON: {:?}", self.peek().kind);
                    break;
                }
            };
        }
        while let Some(tok) = ops.pop() {
            let info = Node::info(&tok);
            let right = if let Some(node) = nodes.pop() {
                Box::new(node)
            } else {
                let op_tok = &tok;
                let end = Span::new(op_tok.col, op_tok.line);
                let next_tok = self.peek();
                let start = Span::new(next_tok.col, next_tok.line);
                Box::new(Node::Error {
                    err: ParserError::new_end(
                        format!("Cannot parse expression"),
                        start,
                        end,
                        op_tok.pointer,
                    ),
                })
            };
            let left = if let Some(node) = nodes.pop() {
                Box::new(node)
            } else {
                let next_tok = self.peek();
                let end = Span::new(next_tok.col, next_tok.line);
                let op_tok = &tok;
                let start = Span::new(op_tok.col, op_tok.line);
                Box::new(Node::Error {
                    err: ParserError::new_end(
                        format!("Cannot parse expression"),
                        start,
                        end,
                        op_tok.pointer,
                    ),
                })
            };
            let op = Operator::from_token(tok.kind).unwrap();
            let node;
            if is_assign_operator(tok.kind) {
                node = Node::AssignStmt {
                    ident: left,
                    op,
                    value: right,
                    info,
                    r: None,
                }
            } else {
                node = Node::BinaryExpr {
                    op,
                    left,
                    right,
                    kind: "BinaryExpr",
                    ty: None,
                    info,
                }
            }
            nodes.push(node);
        }
        nodes.pop().unwrap()
    }
    fn parse_primary(&mut self) -> Node<'a> {
        match self.peek().kind {
            TokenType::IntLiteral | TokenType::FloatLiteral | TokenType::BoolLiteral => {
                self.parse_literal()
            }
            TokenType::Ident => {
                let (ident_op, is_error) = self.parse_ident();
                if is_error.is_some() {
                    is_error.unwrap()
                } else {
                    let ident = ident_op.unwrap();
                    Node::IdentExpr {
                        name: ident.ident,
                        r: None,
                        ty: None,
                        info: ident.info,
                    }
                }
            }
            /* TODO: Work on this when you support vectors
            TokenType::OpenSquareBracket => {
                self.next();
                let args = self.parse_args(TokenType::CloseSquareBracket);

            }
            */
            _ => syntax_error!(self.peek(), "Unexpected token"),
        }
    }
    fn parse_literal(&mut self) -> Node<'a> {
        let token = self.next();
        let info = Node::info(&token);
        match token.kind {
            TokenType::IntLiteral => {
                let try_v = token.pointer.parse::<i128>();
                let v = match try_v {
                    Ok(v) => v,
                    Err(e) => {
                        return syntax_error!(token, format!("Invalid integer '{:?}'", e));
                    }
                };
                let mut ty = DataType::Signed32;
                let mut size: usize = 4;
                if self.peek().kind == TokenType::As {
                    let (_ty, is_error) = self.parse_as();
                    if is_error.is_some() {
                        return is_error.unwrap();
                    }
                    ty = _ty;
                    size = ty.get_size();
                }
                Node::IntLit { v, size, ty, info }
            }

            TokenType::FloatLiteral => {
                let try_v = token.pointer.parse::<f64>();
                let v = match try_v {
                    Ok(v) => v,
                    Err(e) => {
                        return syntax_error!(token, format!("Invalid float '{:?}'", e));
                    }
                };
                let mut ty = DataType::Signed32;
                let mut size: usize = 4;
                if self.peek().kind == TokenType::As {
                    let (_ty, is_error) = self.parse_as();
                    if is_error.is_some() {
                        return is_error.unwrap();
                    }
                    ty = _ty;
                    size = ty.get_size();
                }
                Node::FloatLit { v, size, ty, info }
            }
            TokenType::BoolLiteral => {
                let v = token.pointer.parse::<bool>().unwrap();
                Node::BooleanLit { v, info }
            }
            x => {
                syntax_error!(token, format!("Unexpected token '{:?}'", x))
            }
        }
    }
    fn peek(&mut self) -> &Token<'a> {
        self.stream.peek()
    }
    fn next(&mut self) -> Token<'a> {
        let token = self.stream.next();
        token
    }
}

fn is_operator(ty: TokenType) -> bool {
    match ty {
        x if is_assign_operator(x) || is_binary_operator(x) || is_unary_operator(x) => true,
        _ => false,
    }
}

fn is_assign_operator(ty: TokenType) -> bool {
    match ty {
        TokenType::AssignNew => true,
        TokenType::AssignPlus => true,
        TokenType::AssignMinus => true,
        TokenType::AssignMultiply => true,
        TokenType::AssignPower => true,
        TokenType::AssignAnd => true,
        TokenType::AssignOr => true,
        TokenType::AssignDivide => true,
        TokenType::AssignModolus => true,
        TokenType::AssignBinaryAnd => true,
        TokenType::AssignBinaryOr => true,
        TokenType::AssignBinaryXor => true,
        TokenType::Assign => true,
        _ => false,
    }
}
fn is_binary_operator(ty: TokenType) -> bool {
    match ty {
        TokenType::Plus => true,
        TokenType::Minus => true,
        TokenType::Multiply => true,
        TokenType::Power => true,
        TokenType::Divide => true,
        TokenType::Modolus => true,
        TokenType::And => true,
        TokenType::Or => true,
        TokenType::Not => true,
        TokenType::BinaryAnd => true,
        TokenType::BinaryOr => true,
        TokenType::BinaryXor => true,
        TokenType::Equality => true,
        TokenType::NotEquality => true,
        TokenType::GreaterThan => true,
        TokenType::LesserThan => true,
        TokenType::GreaterThanOrEqual => true,
        TokenType::LesserThanOrEqual => true,
        x if is_assign_operator(x) => true,
        _ => false,
    }
}
fn is_unary_operator(ty: TokenType) -> bool {
    match ty {
        TokenType::Not => true,
        TokenType::Increment => true,
        TokenType::Decrement => true,
        _ => false,
    }
}

fn is_datatype(ty: TokenType) -> bool {
    match ty {
        TokenType::U8 => true,
        TokenType::U16 => true,
        TokenType::U32 => true,
        TokenType::U64 => true,
        TokenType::I8 => true,
        TokenType::I16 => true,
        TokenType::I32 => true,
        TokenType::I64 => true,
        TokenType::F32 => true,
        TokenType::F64 => true,
        TokenType::Bool => true,
        _ => false,
    }
}

macro_rules! syntax_error {
    ($node:expr, $msg:expr $(,)?) => {{
        use crate::parser::{error::ParserError, node::Node};
        let node = $node;
        let info = Node::info(&node);
        let p = node.pointer;
        let err = ParserError::new(
            format!("{} <- Syntax Error: {}", info.log(), $msg),
            info.span(),
            p,
        );
        Node::Error { err }
    }}; // ($t:ident, $str:ident) => {{
        //     use crate::parser::{error::ParserError, node::Node};
        //     let info = Node::info($t);
        //     let err = ParserError::new(
        //         format!("{} <- Syntax Error: {}", $d.log(), $str),
        //         $d.span(),
        //         $p,
        //     );
        //     let error_node = Node::Error { err };
        //     return error_node;
        // }};
        // ($d:ident, $str:expr, $p:ident) => {{
        //     use crate::parser::{error::ParserError, node::Node};
        //     let err = ParserError::new(
        //         format!("{} <- Syntax Error: {}", $d.log(), $str),
        //         $d.span(),
        //         $p,
        //     );
        //     let error_node = Node::Error { err };
        //     return error_node;
        // }}; // ($d:ident, $($arg:tt)*) => {{
        //     panic!("{} <- Syntax Error: {}", $d.log(), format_args!($($arg)*));
        // }};
        // ($($arg:tt)*) => {{
        //     panic!("Syntax Error: {}", format_args!($($arg)*));
        // }};
}
pub(crate) use syntax_error;
use z_common::{dpanic, dprintln};

#[cfg(test)]
pub mod tests;
