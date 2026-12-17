use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{
    analyzer::{
        scope::{
            Scope, ScopeList,
            ScopeRes::{self},
        },
        symbol::{Symbol, SymbolType},
    },
    parser::{
        dt::DataType,
        node::{
            Ident,
            Node::{self},
            SymbolRef,
        },
        ops::Operator,
    },
};
use z_common::{dpanic, dprintln};
pub mod scope;
pub mod symbol;

pub fn gen_ident_id(ident: &str) -> u32 {
    let id: u32 = 0xbeef;
    let mut whole_chunk: u32 = 0;
    for (i, &chunk) in ident.as_bytes().iter().enumerate() {
        match i % 4_usize {
            0 => {
                whole_chunk = chunk as u32;
            }
            1 => {
                whole_chunk |= (chunk as u32) << 8_usize;
            }
            2 => {
                whole_chunk |= (chunk as u32) << 16_usize;
            }
            3 => {
                whole_chunk |= (chunk as u32) << 24_usize;
            }
            _ => panic!("Something wrong happened"),
        }
    }
    id ^ !(whole_chunk)
}

pub struct Analyzer {
    pub scopes: ScopeList,
    pub tables: Vec<Rc<RefCell<HashMap<u32, Rc<RefCell<Symbol>>>>>>,
    fn_path: Vec<String>,
}
impl Analyzer {
    pub fn new() -> Self {
        let mut tables: Vec<Rc<RefCell<HashMap<u32, Rc<RefCell<Symbol>>>>>> = Vec::new();
        let global_table = Rc::new(RefCell::new(HashMap::new()));
        tables.push(global_table.clone());

        let global_scope = Scope::base(global_table.clone());
        let scopes = ScopeList::new(Box::new(global_scope));
        Self {
            scopes,
            tables,
            fn_path: vec![],
        }
    }

    pub fn scope_check(&mut self, node: &mut Box<Node>) -> Option<SymbolType> {
        match &mut **node {
            Node::Program { statements, .. } => {
                let mut ty: Option<SymbolType> = None;
                for stmt in statements {
                    ty = self.scope_check(stmt);
                }
                let scope = self.scopes.get();
                // TODO: Make it more dynamic but with some flags
                let entrypoint_name = "main";
                let ep_id = gen_ident_id(entrypoint_name);
                match scope.lookup(&ep_id) {
                    Some(ScopeRes::Local(_)) => {}
                    _ => {
                        #[cfg(not(test))]
                        panic!("Cannot find entrypoint function '{}'", entrypoint_name);
                    }
                }
                ty
            }
            Node::LetDecl {
                decl, info, value, ..
            } => {
                let immutable = false;
                let ident = decl.ident;
                let id = gen_ident_id(ident.as_str());
                let ty = self.scope_check(value);
                let decl_ty = SymbolType::from_datatype(decl.ty);
                if ty.is_some() && decl_ty.is_some() && ty != decl_ty {
                    panic!(
                        "Both '{:#?}' and '{:#?}' should be the same type",
                        ty, decl.ty
                    )
                }
                let scope = self.scopes.get();
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(_)) => {
                        dpanic!(info, "Redeclaration of '{:?}'", decl)
                    }
                    _ => {
                        decl.r = Some(self.scopes.declare(ident.as_str(), ty.clone(), immutable));
                        decl.ty = DataType::from_symbol(ty);
                    }
                }
                None
            }
            Node::ConstDecl {
                decl, info, value, ..
            } => {
                let ident = decl.ident;
                let id = gen_ident_id(ident.as_str());
                let ty = &self.scope_check(value);
                let decl_ty = SymbolType::from_datatype(decl.ty);
                if ty.is_none() || !ty.as_ref().unwrap().clone().is_initialized() {
                    panic!("Cannot declare constant '{}' without initial value", ident)
                }
                if *ty != decl_ty {
                    panic!(
                        "Both '{:#?}' and '{:#?}' should be the same type",
                        ty, decl.ty
                    )
                }
                let scopes = &mut self.scopes;
                let scope = scopes.get();
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(_)) => {
                        dpanic!(info, "Redeclaration of '{}'", ident);
                    }
                    _ => {
                        decl.r = Some(scopes.declare(ident.as_str(), ty.clone(), true));
                    }
                }
                None
            }
            Node::IdentExpr { name, info, r, ty } => {
                let scope = self.scopes.get();
                let id = gen_ident_id(name.as_str());
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(a)) | Some(ScopeRes::Outer(a)) => {
                        let sym = a.borrow();
                        // dprintln!("Found: {:#?}", sym);
                        *r = Some(SymbolRef::new(id, sym.depth().clone()));
                        let _ty = sym.get_type();
                        *ty = DataType::from_symbol(_ty.clone());
                        _ty.clone()
                    }
                    None => dpanic!(info, "Undeclared Variable '{}'", name), //panic!(" on line {}", name, info.line),
                }
            }
            Node::IntLit { ty, .. } => SymbolType::from_datatype(Some(*ty)),
            Node::FloatLit { ty, .. } => SymbolType::from_datatype(Some(*ty)),
            Node::BooleanLit { .. } => Some(SymbolType::Boolean),
            Node::Dynamic => Some(SymbolType::Uninitialized),
            Node::AssignStmt {
                ident,
                value,
                info,
                r,
                op,
                ..
            } => {
                let name: &str;
                if let Node::IdentExpr { name: _name, .. } = &**ident {
                    name = _name.as_str();
                } else {
                    panic!("Unexpected Error: expected identifier got '{:?}'", ident)
                }
                let id = gen_ident_id(name);

                let current_depth = self.tables.len() - 1;

                let lookup_res = {
                    let scope = self.scopes.get();
                    match scope.lookup(&id) {
                        Some(ScopeRes::Local(a)) => {
                            let v = a.borrow();
                            Some((true, v.is_const(), v.depth().clone(), v.get_type().clone()))
                        }
                        Some(ScopeRes::Outer(a)) => {
                            let v = a.borrow();
                            Some((false, v.is_const(), v.depth().clone(), v.get_type().clone()))
                        }
                        None => None,
                    }
                };

                match lookup_res {
                    Some((local, is_const, decl_depth, expected_ty)) => {
                        if op == &Operator::AssignNew && local {
                            panic!("Cannot declare an existing variable '{}'", name);
                        }
                        if is_const {
                            panic!("Cannot reassign a constant '{}' value", name);
                        }

                        let rhs_ty = self.scope_check(value);
                        if rhs_ty != expected_ty {
                            panic!(
                                "The new value {:?} should have the same type {:?} as the variable",
                                rhs_ty, expected_ty
                            );
                        }

                        *r = Some(SymbolRef::new(id, decl_depth));
                    }
                    None => {
                        if op == &Operator::AssignNew {
                            let new_ty = self.scope_check(value);

                            self.scopes.declare(name, new_ty, false);

                            *r = Some(SymbolRef::new(id, current_depth));
                        } else {
                            dpanic!(info, "Undeclared Variable '{}'", name);
                        }
                    }
                }
                None
            }
            Node::ReturnExpr { node, .. } => self.scope_check(node),

            Node::UnaryExpr {
                node, info, ty, op, ..
            } => {
                let mut node_mut = node;
                match self.scope_check(&mut node_mut) {
                    // TODO: Check the types
                    Some(x) if x.is_literal() => {
                        *ty = DataType::from_symbol(Some(x.clone()));
                        if *op == Operator::Not {
                            Some(SymbolType::Boolean)
                        } else {
                            Some(x)
                        }
                    }
                    y => panic!(
                        "This type '{:#?}' is not supported in UnaryExpr\n: Error: {:#?}",
                        y, info
                    ),
                }
            }
            Node::BinaryExpr {
                left,
                right,
                info,
                ty,
                op,
                ..
            } => {
                let left_ty = match self.scope_check(left) {
                    Some(x) if x.is_literal() => {
                        *ty = DataType::from_symbol(Some(x.clone()));
                        x
                    }
                    y => panic!(
                        "This type '{:#?}' is not supported in BinaryExpr\n: Error: {:#?}",
                        y, info
                    ),
                };
                let right_ty = match self.scope_check(right) {
                    Some(x) if x.is_literal() => x,
                    y => panic!(
                        "This type '{:#?}' is not supported in BinaryExpr\n: Error: {:#?}",
                        if y.is_some() { y } else { None },
                        info
                    ),
                };
                if op.is_logical_operator() && !left_ty.is_bool() && !right_ty.is_bool() {
                    dpanic!(
                        info,
                        "Both '{:#?}' and '{:#?}' should be boolean",
                        left,
                        right
                    );
                }
                if op.is_compare_operator() {
                    return Some(SymbolType::Boolean);
                }
                if right_ty != left_ty {
                    panic!(
                        "Both '{:#?}' and '{:#?}' should be the same type",
                        left, right
                    )
                }
                Some(left_ty)
            }
            Node::DataType(dt) => SymbolType::from_datatype(Some(*dt)),
            // ### Function
            Node::FunctionDecl {
                decl,
                params,
                block,
                info,
                ..
            } => {
                let id = gen_ident_id(decl.ident.as_str());
                dprintln!("fun id: {} of {}", id, decl.ident.as_str());
                let scope = self.scopes.get();
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(_)) => {
                        dpanic!(info, "Redeclaration of '{:?}' function", decl.ident)
                    }
                    _ => {
                        let table = Rc::new(RefCell::new(HashMap::new()));
                        self.tables.push(table.clone());
                        let depth = self.tables.len() - 1;
                        let mut _params = vec![];
                        for param in params {
                            let ty = SymbolType::from_datatype(param.ty).unwrap_or_else(|| {
                                dpanic!(
                                    info,
                                    "Either type wasn't explicitly type or unsupported type"
                                )
                            });
                            _params.push(ty.clone());
                            let sym = Symbol::new(param.ident.as_str(), Some(ty), depth);
                            param.r = Some(SymbolRef {
                                id: sym.get_id(),
                                depth,
                            });

                            table
                                .borrow_mut()
                                .insert(sym.get_id().clone(), Rc::new(RefCell::new(sym)));
                        }
                        let mut ret_ty = None;
                        if decl.ty.is_some() {
                            ret_ty = SymbolType::from_datatype(decl.ty);
                        }
                        let ty = SymbolType::Fn {
                            params: _params,
                            ty: Box::new(ret_ty.clone()),
                        };
                        decl.r = Some(self.scopes.declare(
                            decl.ident.as_str(),
                            Some(ty.clone()),
                            true,
                        ));
                        let old;
                        dprintln!("MANGling");
                        let mangled =
                            if !self.fn_path.is_empty() || decl.ident.as_str().contains("::") {
                                old = decl.ident;
                                format!("{}::{}", self.fn_path.join("::"), decl.ident)
                            } else {
                                old = decl.ident;
                                decl.ident.to_string()
                            };
                        dprintln!("MANGled {}", mangled);
                        let leaked: &'static str = Box::leak(mangled.into_boxed_str());
                        decl.ident = Ident::new(leaked);
                        let local_scope = Box::new(Scope::base(table.clone()));
                        self.scopes.push(local_scope, depth);
                        self.fn_path.push(String::from(old.as_str()));
                        let actual_ret_ty = match self.scope_check(block) {
                            Some(x) if x.is_literal() => Some(x),
                            None => None,
                            y => panic!(
                                "This type '{:#?}' is not supported as Function return type\n: Error: {:#?}",
                                y.unwrap(),
                                info
                            ),
                        };
                        self.fn_path.pop();
                        if ret_ty.clone() != actual_ret_ty {
                            dpanic!(
                                info,
                                "Function return type '{:#?}' should match actual returned type '{:#?}'",
                                ret_ty,
                                actual_ret_ty
                            )
                        }
                        Some(ty)
                    }
                }
            }
            Node::Block {
                statements,
                depth,
                is_body,
                ..
            } => {
                let mut ty: Option<SymbolType> = None;
                let last_node: Option<&mut Box<Node>>;
                let table: Rc<RefCell<HashMap<u32, Rc<RefCell<Symbol>>>>>;
                if !*is_body {
                    table = Rc::new(RefCell::new(HashMap::new()));
                    *depth = Some(self.tables.len() - 1);
                    self.tables.push(table.clone());
                    let local_scope = Box::new(Scope::base(table));
                    self.scopes.push(local_scope, (*depth).unwrap());
                } else {
                    *depth = Some(self.tables.len() - 1);
                }
                for stmt in statements.iter_mut() {
                    ty = self.scope_check(stmt);
                }
                last_node = statements.iter_mut().last();
                if last_node.is_some() {
                    let node = last_node.unwrap();
                    ty = match &**node {
                        Node::ReturnExpr { .. } => ty,
                        Node::Block { .. } => self.scope_check(node),
                        _ => None,
                    };
                }
                self.scopes.pop();

                // self.tables.pop();
                // dprintln!("RETURN BLOCK TY {:#?}", ty);
                ty
            }
            Node::CallExpr {
                ident,
                args,

                info,
                r,
                ..
            } => {
                let name: &str;
                let mangled;
                if let Node::IdentExpr { name: _name, .. } = &mut **ident {
                    let ident_name = _name.into_str();
                    mangled = if !self.fn_path.is_empty() || ident_name.contains("::") {
                        _name.to_string()
                    } else {
                        format!("{}::{}", self.fn_path.join("::"), _name)
                    };
                    let leaked: &'static str = Box::leak(mangled.into_boxed_str());
                    name = ident_name;
                    _name.replace(leaked);
                    dprintln!("DD");
                    dprintln!("ident name: {}", ident_name);
                    dprintln!("working name: {}", name);
                } else {
                    dpanic!(
                        info,
                        "Unexpected Error: expected identifier got '{:?}'",
                        ident
                    )
                }
                let last_name = match name.rsplit_once("::") {
                    None => name,
                    found => found.unwrap().1,
                };
                let id = gen_ident_id(last_name);
                dprintln!("call id: {} of {}", id, last_name);
                let scope = self.scopes.get();
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(a)) | Some(ScopeRes::Outer(a)) => {
                        let sym = a.borrow();
                        *r = Some(SymbolRef::new(sym.get_id(), sym.depth()));
                        let SymbolType::Fn { params, ty: ret_ty } = sym.get_type().clone().unwrap()
                        else {
                            dpanic!(info, "'{}' is not a function to be called", name)
                        };
                        if params.len() != args.len() {
                            dpanic!(info, "Arguments should match paramters in length");
                        }
                        // TODO: You have parsed types but didn't store arguments in sym table
                        for i in 0..args.len() {
                            let arg = &mut args[i];
                            let arg_ty = self.scope_check(arg);
                            let param_ty = Some(params[i].clone());
                            if arg_ty != param_ty {
                                dpanic!(
                                    info,
                                    "Argument '${}' type should match paramter ${}",
                                    i,
                                    i
                                );
                            }
                        }
                        *ret_ty
                    }
                    None => dpanic!(info, "Undeclared function '{}'", name),
                }
            }
            Node::Empty => None,
            Node::Error { err } => {
                dpanic!("{:?}", err)
            } //_ => SymbolType::Void,
        }
    }
}

#[cfg(test)]
#[deny(dead_code)]
mod tests;
