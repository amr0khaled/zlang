use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use crate::{
    analyzer::{
        error::SemaError,
        scope::{
            Scope, ScopeList,
            ScopeRes::{self},
        },
        symbol::{Store, Symbol, SymbolStore, SymbolType},
    },
    parser::{
        dt::DataType,
        error::{Range, Span},
        node::{
            Ident,
            Node::{self},
            NodeDetails, SymbolRef,
        },
        ops::Operator,
    },
};
use z_common::{dformat, dpanic, dprintln};
pub mod error;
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
            _ => dpanic!("Something wrong happened"),
        }
    }
    id ^ !(whole_chunk)
}

pub struct Analyzer {
    pub scopes: ScopeList,
    pub tables: SymbolStore<symbol::Key, symbol::Value>,
    fn_path: Vec<String>,
    errors: Vec<SemaError>,
}
impl Analyzer {
    pub fn new() -> Self {
        let mut tables = SymbolStore::new();
        let (global_table, _) = tables.new_map();
        let global_scope = Scope::base(Arc::clone(&global_table));
        let scopes = ScopeList::new(Box::new(global_scope));
        Self {
            scopes,
            tables,
            fn_path: vec![],
            errors: vec![],
        }
    }

    pub fn scope_check(&mut self, node: &mut Box<Node>) -> Option<SymbolType> {
        let node_range = {
            let info = node.inf();
            if info.is_some() {
                Some(info.unwrap().range())
            } else {
                None
            }
        };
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
                        dpanic!("Cannot find entrypoint function '{}'", entrypoint_name);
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
                    if node_range.is_some() {
                        let message = dformat!(
                            info,
                            "Expected '{:?}' data type, got '{:?}'",
                            ty.clone().unwrap_or(SymbolType::Uninitialized),
                            decl.ty.unwrap_or(DataType::Void)
                        );
                        self.errors.push(SemaError::new(
                            message,
                            node_range.unwrap().clone(),
                            info.ptr(),
                        ))
                    }
                }
                let scope = self.scopes.get();
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(_)) => self.errors.push(SemaError::new(
                        dformat!(info, "Redeclaration of '{:?}'", decl),
                        decl.info.range(),
                        decl.ident.as_ptr(),
                    )),
                    _ => {
                        decl.r = Some(self.scopes.declare(ident.as_str(), ty.clone(), immutable));
                        if let Some(mut err) = self.scopes.get_error() {
                            err.range = decl.info.range();
                            self.errors.push(err);
                        }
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
                    self.errors.push(SemaError::new(
                        dformat!(
                            info,
                            "Cannot declare constant '{}' without initial value",
                            ident
                        ),
                        decl.info.range(),
                        ident.as_ptr(),
                    ))
                }
                if *ty != decl_ty {
                    let error;
                    if let range = value.get_range()
                        && range.is_some()
                    {
                        error = SemaError::new(
                            dformat!(
                                "Expected '{:?}' data type, got '{:?}'",
                                ty.clone().unwrap_or(SymbolType::Uninitialized),
                                decl.ty.unwrap_or(DataType::Void)
                            ),
                            range.unwrap().clone(),
                            decl.ident.as_ptr(),
                        );
                    } else {
                        error = self.default_error(*info);
                    }
                    self.errors.push(error)
                }
                let scopes = &mut self.scopes;
                let scope = scopes.get();
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(_)) => self.errors.push(SemaError::new(
                        dformat!(info, "Redeclaration of '{:?}'", decl),
                        decl.info.range(),
                        decl.ident.as_ptr(),
                    )),
                    _ => {
                        decl.r = Some(scopes.declare(ident.as_str(), ty.clone(), true));
                        if let Some(mut err) = self.scopes.get_error() {
                            err.range = decl.info.range();
                            self.errors.push(err);
                        }
                    }
                }
                None
            }
            Node::IdentExpr { name, info, r, ty } => {
                let scope = self.scopes.get();
                let id = gen_ident_id(name.as_str());
                match scope.lookup(&id) {
                    Some(ScopeRes::Local(a)) | Some(ScopeRes::Outer(a)) => {
                        let sym = a.lock().unwrap();
                        // dprintln!("Found: {:#?}", sym);
                        *r = Some(SymbolRef::new(id, sym.depth().clone()));
                        let _ty = sym.get_type();
                        *ty = DataType::from_symbol(_ty.clone());
                        _ty.clone()
                    }
                    None => {
                        self.errors.push(SemaError::new(
                            dformat!(info, "Undeclared Variable '{}'", name),
                            info.range(),
                            info.ptr(),
                        ));
                        None
                    } //dpanic!(info," on line {}", name, info.line),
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
                let mut ident_clone = ident.clone();
                let range = ident_clone.get_range();
                if let Node::IdentExpr { name: _name, .. } = &**ident {
                    name = _name.as_str();
                } else {
                    let error;
                    if range.is_some() {
                        error = SemaError::new(
                            dformat!(
                                info,
                                "Unexpected Error: expected identifier got '{:?}'",
                                ident
                            ),
                            range.unwrap().clone(),
                            info.ptr(),
                        );
                    } else {
                        error = self.default_error(*info);
                    }
                    self.errors.push(error);
                    return None;
                }
                let id = gen_ident_id(name);

                let current_depth = self.tables.len() - 1;

                let lookup_res = {
                    let scope = self.scopes.get();
                    match scope.lookup(&id) {
                        Some(ScopeRes::Local(a)) => {
                            let v = a.lock().unwrap();
                            Some((true, v.is_const(), v.depth().clone(), v.get_type().clone()))
                        }
                        Some(ScopeRes::Outer(a)) => {
                            let v = a.lock().unwrap();
                            Some((false, v.is_const(), v.depth().clone(), v.get_type().clone()))
                        }
                        None => None,
                    }
                };

                match lookup_res {
                    Some((local, is_const, decl_depth, expected_ty)) => {
                        let error;
                        if (op == &Operator::AssignNew && local) || is_const {
                            if range.is_none() {
                                error = self.default_error(*info);
                            } else if is_const {
                                error = SemaError::new(
                                    dformat!(info, "Cannot reassign a constant '{}' value", name),
                                    range.unwrap().clone(),
                                    info.ptr(),
                                );
                            } else {
                                error = SemaError::new(
                                    dformat!(
                                        info,
                                        "Cannot declare an existing variable '{}'",
                                        name
                                    ),
                                    range.unwrap().clone(),
                                    info.ptr(),
                                );
                            }
                            self.errors.push(error);
                        }

                        let rhs_ty = self.scope_check(value);
                        if rhs_ty != expected_ty {
                            let error;
                            if let range = value.get_range()
                                && range.is_some()
                            {
                                error = SemaError::new(
                                    dformat!(
                                        "The new value {:?} should have the same type {:?} as the variable",
                                        rhs_ty,
                                        expected_ty
                                    ),
                                    range.unwrap().clone(),
                                    info.ptr(),
                                );
                            } else {
                                error = self.default_error(*info);
                            }
                            self.errors.push(error)
                        }

                        *r = Some(SymbolRef::new(id, decl_depth));
                    }
                    None => {
                        if op == &Operator::AssignNew {
                            let new_ty = self.scope_check(value);

                            self.scopes.declare(name, new_ty, false);
                            if let Some(mut err) = self.scopes.get_error() {
                                let error;
                                if range.is_some() {
                                    err.range = info.range();
                                    error = err;
                                } else {
                                    error = self.default_error(*info);
                                }
                                self.errors.push(error);
                            }

                            *r = Some(SymbolRef::new(id, current_depth));
                        } else {
                            let error;
                            if range.is_none() {
                                error = self.default_error(*info);
                            } else {
                                error = SemaError::new(
                                    dformat!(info, "Undeclared Variable '{}'", name),
                                    range.unwrap().clone(),
                                    info.ptr(),
                                );
                            }
                            self.errors.push(error);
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
                    y => {
                        let range = node_mut.get_range();
                        let error;
                        if range.is_some() {
                            error = SemaError::new(
                                dformat!("This type '{:?}' is not supported in UnaryExpr", y),
                                range.unwrap().clone(),
                                info.ptr(),
                            );
                        } else {
                            error = self.default_error(*info);
                        }
                        self.errors.push(error);
                        None
                    }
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
                    y => {
                        let range = left.get_range();
                        let error;
                        if range.is_some() {
                            error = SemaError::new(
                                dformat!(
                                    info,
                                    "This type '{:?}' is not supported in BinaryExpr",
                                    y
                                ),
                                range.unwrap().clone(),
                                info.ptr(),
                            );
                        } else {
                            error = self.default_error(*info)
                        }
                        self.errors.push(error);
                        SymbolType::Uninitialized
                    }
                };
                let right_ty = match self.scope_check(right) {
                    Some(x) if x.is_literal() => x,
                    y => {
                        let range = right.get_range();
                        let error;
                        if range.is_some() {
                            error = SemaError::new(
                                dformat!(
                                    info,
                                    "This type '{:?}' is not supported in BinaryExpr",
                                    y
                                ),
                                range.unwrap().clone(),
                                info.ptr(),
                            );
                        } else {
                            error = self.default_error(*info)
                        }
                        self.errors.push(error);
                        SymbolType::Uninitialized
                    }
                };
                if op.is_logical_operator() && !left_ty.is_bool() && !right_ty.is_bool() {
                    self.errors.push(SemaError::new(
                        dformat!(
                            info,
                            "Both '{:?}' and '{:?}' should be boolean",
                            left_ty,
                            right_ty
                        ),
                        info.range(),
                        info.ptr(),
                    ));
                }
                if op.is_compare_operator() {
                    return Some(SymbolType::Boolean);
                }
                if right_ty != left_ty {
                    self.errors.push(SemaError::new(
                        dformat!(
                            info,
                            "Both '{:?}' and '{:?}' should be the same type",
                            left_ty,
                            right_ty
                        ),
                        info.range(),
                        info.ptr(),
                    ));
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
                        self.errors.push(SemaError::new(
                            dformat!(info, "Redeclaration of '{:?}' function", decl.ident),
                            decl.info.range(),
                            decl.ident.as_ptr(),
                        ));
                        return None;
                    }
                    _ => {
                        let (table, depth) = self.tables.new_map();
                        let mut _params = vec![];
                        for param in params {
                            let ty = SymbolType::from_datatype(param.ty).unwrap_or_else(|| {
                                self.errors.push(SemaError::new(
                                    dformat!(
                                        info,
                                        "Either type wasn't explicitly type or unsupported type"
                                    ),
                                    info.range(),
                                    info.ptr(),
                                ));
                                SymbolType::Uninitialized
                            });
                            _params.push(ty.clone());
                            let sym = Symbol::new(param.ident.as_str(), Some(ty), depth);
                            param.r = Some(SymbolRef {
                                id: sym.get_id(),
                                depth,
                            });
                            table
                                .lock()
                                .unwrap()
                                .insert(sym.get_id().clone(), Arc::new(Mutex::new(sym)));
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
                        if let Some(mut err) = self.scopes.get_error() {
                            err.range = decl.info.range();
                            self.errors.push(err);
                        }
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
                            y => {
                                let range = block.get_range();
                                let error;
                                if range.is_some() {
                                    error = SemaError::new(
                                        dformat!(
                                            "This type '{:?}' is not supported as Function return type\n: Error: {:#?}",
                                            y.unwrap(),
                                            info
                                        ),
                                        range.unwrap().clone(),
                                        info.ptr(),
                                    );
                                } else {
                                    error = self.default_error(*info);
                                }
                                self.errors.push(error);
                                None
                            }
                        };
                        self.fn_path.pop();
                        if ret_ty.clone() != actual_ret_ty {
                            self.errors.push(SemaError::new(dformat!(
                                info,
                                "Function return type '{:?}' should match actual returned type '{:#?}'",
                                ret_ty,
                                actual_ret_ty
                            ), decl.info.range(),
                                decl.ident.as_ptr()
                                ));
                            None
                        } else {
                            Some(ty)
                        }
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
                    let (table, _depth) = self.tables.new_map();
                    *depth = Some(_depth);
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
                let mut ident_clone = ident.clone();
                let range = ident_clone.get_range();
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
                    let error;
                    if range.is_some() {
                        error = SemaError::new(
                            dformat!(
                                info,
                                "Unexpected Error: expected identifier got '{:?}'",
                                ident
                            ),
                            range.unwrap().clone(),
                            info.ptr(),
                        );
                    } else {
                        error = self.default_error(*info)
                    }
                    self.errors.push(error);
                    return None;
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
                        let sym = a.lock().unwrap();
                        *r = Some(SymbolRef::new(sym.get_id(), sym.depth()));
                        let SymbolType::Fn { params, ty: ret_ty } = sym.get_type().clone().unwrap()
                        else {
                            let error;
                            if range.is_some() {
                                error = SemaError::new(
                                    dformat!(info, "'{}' is not a function to be called", name),
                                    range.unwrap().clone(),
                                    info.ptr(),
                                );
                            } else {
                                error = self.default_error(*info);
                            }
                            self.errors.push(error);
                            return None;
                        };
                        if params.len() != args.len() {
                            self.errors.push(SemaError::new(
                                dformat!(info, "Arguments should match paramters in length"),
                                info.range(),
                                info.ptr(),
                            ));
                        }
                        // TODO: You have parsed types but didn't store arguments in sym table
                        for i in 0..args.len() {
                            let arg = &mut args[i];
                            let arg_ty = self.scope_check(arg);
                            let param_ty = Some(params[i].clone());
                            if arg_ty != param_ty {
                                let range = arg.get_range();
                                let error;
                                if range.is_some() {
                                    error = SemaError::new(
                                        dformat!(
                                            info,
                                            "Argument '${}' type should match paramter ${}",
                                            i,
                                            i
                                        ),
                                        range.unwrap().clone(),
                                        info.ptr(),
                                    );
                                } else {
                                    error = self.default_error(*info);
                                }
                                self.errors.push(error)
                            }
                        }
                        *ret_ty
                    }
                    None => {
                        self.errors.push(SemaError::new(
                            dformat!(info, "Undeclared function '{}'", name),
                            info.range(),
                            info.ptr(),
                        ));
                        None
                    }
                }
            }
            Node::Empty => None,
            Node::Error { err } => {
                self.errors.push(SemaError::from_parse(err));
                None
            } //_ => SymbolType::Void,
        }
    }
    fn default_error(&self, info: NodeDetails) -> SemaError {
        SemaError::new(
            String::from("Unable to range this expression"),
            info.range(),
            info.ptr(),
        )
    }
    pub fn get_errors(&self) -> Vec<SemaError> {
        self.errors.clone()
    }
    pub fn reset(&mut self) {
        self.errors.clear();
    }

    // fn get_range(&self, node: &mut Box<Node>) -> Option<Range> {
    //     match &mut **node {
    //         Node::IdentExpr { name, info, .. } => {
    //             let start = info.range().start;
    //             let mut end = start.clone();
    //             end.col += name.utf16_count();
    //             Some(Range::new(start, Some(end)))
    //         }
    //         Node::UnaryExpr {
    //             op,
    //             node,
    //             kind,
    //             ty,
    //             info,
    //         } => {
    //             let start = info.range().start;
    //             let mut end = start.clone();
    //             end.col += name.utf16_count();
    //             Some(Range::new(start, Some(end)))
    //         }
    //         Node::BinaryExpr {
    //             op,
    //             left,
    //             right,
    //             kind,
    //             ty,
    //             info,
    //         } => todo!(),
    //         Node::CallExpr {
    //             ident,
    //             args,
    //             kind,
    //             info,
    //             r,
    //         } => todo!(),
    //         Node::FunctionDecl {
    //             decl,
    //             params,
    //             block,
    //             kind,
    //             info,
    //         } => todo!(),
    //         Node::LetDecl { value, info, .. } | Node::ConstDecl { value, info, .. } => todo!(),
    //         Node::AssignStmt { value, info, .. } => todo!(),
    //         Node::ReturnExpr { node, info, .. } => {}
    //         Node::Block {
    //             statements, info, ..
    //         } => {}
    //         _ => None,
    //     }
    // }
}

#[cfg(test)]
#[deny(dead_code)]
mod tests;
