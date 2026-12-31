use std::{
    collections::HashMap,
    io::Write,
    process::{Command, Stdio},
};

use rand::distr::{Alphanumeric, SampleString};
use z_common::dpanic;

use crate::{
    ir::{
        ops::{bin, un},
        types::{Id, IrTy, Place, Value},
    },
    mir::types::{
        body::{BodyBuilder, Fun},
        structs::{BasicBlock, LocalDecl, Operand, Rvalue, Statement, Terminator, Ty},
    },
};
mod ops;
mod types;

pub struct LlvmIr {
    fns: Vec<Fun>,
    lines: Vec<String>,
    current: usize,
    width: usize,
    sub: String,
    vars: HashMap<u32, IrTy>,
    locals: u32,
}
const INDENT_SIZE: usize = 2;

impl<'a> LlvmIr {
    pub fn new(fns: Vec<Fun>) -> Self {
        Self {
            fns,
            lines: vec![String::new()],
            current: 0,
            width: 0,
            sub: Alphanumeric.sample_string(&mut rand::rng(), 3),
            vars: HashMap::new(),
            locals: 0,
        }
    }
    fn new_line(&mut self) {
        self.lines.push(String::new());
        self.current += 1;
    }
    fn line(&mut self, text: &str) {
        self.add(text);
        self.new_line();
    }
    fn add(&mut self, text: &str) {
        self.lines[self.current] += &(" ".repeat(self.width) + text);
    }
    fn unindent(&mut self) {
        self.width = self.width.saturating_sub(INDENT_SIZE);
    }
    fn indent(&mut self) {
        self.width = self.width.saturating_add(INDENT_SIZE);
    }
    pub fn build(&mut self) {
        self.add_helpers();
        self.add_entrypoint("main");
        for fun in self.fns.clone() {
            self.eval_fn(&fun);
        }
    }
    fn eval_fn(&mut self, fun: &Fun) {
        let Fun {
            name: _name,
            body,
            sig,
        } = fun;
        let name;
        if fun.name.is_some() {
            name = self.eval_fn_name(_name.clone().unwrap());
        } else {
            name = Alphanumeric.sample_string(&mut rand::rng(), 8);
        }
        let ret_ty = IrTy::from_ty(sig.ty.as_ref());
        let params = {
            let mut line = String::from("(");
            let iter = sig.params.iter();
            let len = iter.len();
            for (i, param) in iter.enumerate() {
                line += &format!("{} %arg{}", IrTy::from_ty(Some(param)).to_ir(), i);
                if i != len - 1 {
                    line += ", ";
                }
            }
            line += ")";
            line
        };
        if name == "__global" {
            self.eval_globals(body);
        } else {
            self.line(&format!("define {} @{}{} {{", ret_ty.to_ir(), name, params));
            self.indent();
            self.eval_locals(fun);
            self.eval_blocks(body);
            self.unindent();
            self.line("}");
        }
        self.locals = 0;
    }
    fn eval_fn_name(&mut self, name: String) -> String {
        let new = name.replace("::", &self.sub);
        String::from(new)
    }
    // TODO: Handle global variables
    fn eval_globals(&mut self, body: &BodyBuilder) {
        let vars = body.get_locals();
        let blocks = body.get_blocks();
        //
    }
    fn eval_locals(&mut self, fun: &Fun) {
        self.line("entry:");
        self.indent();
        let locals = fun.body.get_locals();
        let len = fun.sig.params.len();
        let iter = locals.iter();
        for (i, local) in iter.enumerate() {
            self.local(local);
            if i < len {
                let ty = IrTy::from_ty(Some(&fun.sig.params[i]));
                self.line(&format!(
                    "store {} %arg{}, ptr %{}, align {}",
                    ty.to_ir(),
                    i,
                    i,
                    ty.to_align()
                ));
            }
        }
        self.line("br label %bb0");
        self.unindent();
    }
    fn local(&mut self, local: &LocalDecl) {
        match local.ty {
            Ty::Void | Ty::Fn(_) => return,
            _ => {}
        }
        let ty = IrTy::from_ty(Some(&local.ty));
        self.vars.insert(local.index, ty.clone());
        let mut line = String::from("%");
        line += &local.index.to_string();
        line += &format!(" = alloca {}, ", ty.to_ir());
        line += &format!("align {}", ty.to_align());
        self.line(&line)
    }
    fn tmp(&mut self) -> u32 {
        let tmp = self.locals;
        self.locals += 1;
        tmp
    }
    fn eval_blocks(&mut self, body: &BodyBuilder) {
        let blocks = body.get_blocks();
        for block in blocks {
            self.block(block);
            self.unindent();
        }
        self.unindent();
    }
    fn block(&mut self, block: &BasicBlock) {
        self.line(&format!("bb{}:", block.index));
        self.indent();
        for stmt in &block.stmts {
            self.stmt(stmt);
        }
        if block.terminator.is_none() {
            self.line(&format!("ret void"));
            return;
        }
        let term = block.terminator.clone().unwrap();
        match term {
            Terminator::Goto { target } => self.line(&format!("br label %bb{}", target)),
            Terminator::SwitchInt { .. } => todo!("SwitchInt"),
            Terminator::Call { dest, target, .. } => {
                let tmp = self.fun_call(&term);
                if tmp.is_some() {
                    self.store(&Place::Ref(dest), &Value::Tmp(tmp.unwrap()));
                }
                self.line(&format!("br label %bb{}", target));
            }
            Terminator::Return { target } => {
                if target.is_none() {
                    self.line(&format!("ret void"));
                } else {
                    let ty_op = self.get_ty_from_id(&target.unwrap());
                    if ty_op.is_some() && !ty_op.as_ref().unwrap().is_void() {
                        let tmp = self.load(&Place::Ref(target.unwrap()));
                        self.line(&format!("ret {} %_{}", ty_op.unwrap().to_ir(), tmp));
                    } else {
                        self.line(&format!("ret void"));
                    }
                }
            }
        }
    }
    // TODO: Add 'nsw' and 'nuw' when done overflow wrapping
    fn stmt(&mut self, stmt: &Statement) {
        let Statement::Assign(op, rv) = stmt;
        let place = Place::oper(op);
        let mut line = String::from("");
        let tmp;
        if matches!(op, Operand::Copy(_)) {
            dpanic!("Unexpected Error: cannot use copy on lhs of a statement");
        }
        if let Rvalue::Use(value) = rv {
            let v = Value::oper(value);
            match v.id() {
                Some(_) => {
                    tmp = self.load(&v.to_place());
                    self.store(&place, &Value::Tmp(tmp));
                }
                None => {
                    self.store(&place, &v);
                }
            }
            self.line(&line);
        } else {
            let tmp = self.tmp();
            line += &format!("%_{} = ", tmp);
            match rv {
                Rvalue::BinaryOp(bin_op, lhs, rhs) => {
                    let lhs = Value::oper(lhs);
                    let rhs = Value::oper(rhs);
                    let lhs_ty = self.get_ty(&lhs);
                    let rhs_ty = self.get_ty(&rhs);
                    let is_same_ty = rhs_ty == lhs_ty;
                    let operation = bin::op_to_str(bin_op, &lhs_ty);
                    if operation.is_none() {
                        dpanic!(
                            "Unexpected Error: cannot determine operation {:?} for {:?} and {:?}",
                            bin_op,
                            lhs,
                            rhs
                        )
                    }
                    line += &operation.unwrap();
                    let lhs = match lhs {
                        Value::Ref(_) | Value::Copy(_) => {
                            let tmp = self.load(&lhs.to_place());
                            format!("{} %_{}, ", lhs_ty.to_ir(), tmp)
                        }
                        Value::Tmp(r) => {
                            format!("{} %_{}, ", lhs_ty.to_ir(), r)
                        }
                        Value::Const(_) => {
                            format!("{} {}, ", lhs_ty.to_ir(), lhs.lit())
                        }
                    };
                    let rhs = match rhs {
                        Value::Ref(_) | Value::Copy(_) => {
                            let tmp = self.load(&rhs.to_place());
                            let mut line = String::new();
                            if !is_same_ty {
                                line += &format!("{} ", lhs_ty.to_ir());
                            }
                            line += &format!("%_{}", tmp);
                            line
                        }
                        Value::Tmp(r) => {
                            format!("{} %_{}, ", lhs_ty.to_ir(), r)
                        }
                        Value::Const(_) => {
                            if is_same_ty {
                                format!("{}", rhs.lit())
                            } else {
                                format!("{} {}", rhs_ty.to_ir(), rhs.lit())
                            }
                        }
                    };
                    line += " ";
                    line += &lhs;
                    line += &rhs;
                    self.line(&line)
                }
                Rvalue::UnaryOp(un_op, operand) => {
                    let operand = Value::oper(operand);
                    let ty = self.get_ty(&operand);
                    let op = un::op_to_str(un_op, &ty);
                    if op.is_none() {
                        dpanic!(
                            "Unexpected Error: cannot determine operation {:?} for {:?}",
                            un_op,
                            operand,
                        )
                    }
                    line += &op.unwrap();
                    let oper = match operand {
                        Value::Ref(_) | Value::Copy(_) => {
                            let tmp = self.load(&operand.to_place());
                            format!("%_{}", tmp)
                        }
                        Value::Tmp(r) => {
                            format!("%_{}", r)
                        }
                        Value::Const(_) => {
                            format!("{} {}, ", ty.to_ir(), operand.lit())
                        }
                    };
                    line += " ";
                    line += &oper;
                    if ty.is_bool() {
                        line += &format!("true");
                    } else {
                        line += &format!("-1");
                    }
                    self.line(&line)
                }
                _ => {}
            };
            self.store(&Place::oper(op), &Value::Tmp(tmp));
        }
    }
    fn store(&mut self, lhs: &Place, rhs: &Value) {
        let rhs_ty = self.get_ty(lhs);
        let mut line = format!("store ");
        line += &format!(
            "{} {}, ",
            rhs_ty.to_ir(),
            if let Value::Tmp(id) = rhs {
                format!("%_{}", id)
            } else if let Some(id) = rhs.id() {
                format!("%{}", id)
            } else {
                rhs.lit()
            }
        );
        line += &(match lhs {
            Place::Ref(r) | Place::Copy(r) => format!("ptr %{}, ", r),
            Place::Tmp(r) => format!("ptr %_{}, ", r),
        });
        line += &format!("align {}", rhs_ty.to_align());
        self.line(&line);
    }
    /// If `lhs` is Ref then it was allocated
    /// So I need to make a temp
    /// If `lhs`
    fn load(&mut self, rhs: &Place) -> u32 {
        let ty = self.get_ty(rhs);
        let id = self.get_local_id(rhs);
        let tmp = self.tmp();
        let mut line = format!("%_{} = load ", tmp.clone());
        line += &format!("{}, ", ty.to_ir());
        line += &format!("ptr %{}, ", id);
        line += &format!("align {}", ty.to_align());
        self.line(&line);
        tmp
    }
    fn get_ty(&self, oper: &dyn Id) -> IrTy {
        let id = oper.id();
        let ty: Option<IrTy> = match id {
            Some(id) => self.vars.get(id).cloned(),
            None => {
                if let Some(Value::Const(constant)) = oper.as_any().downcast_ref::<Value>() {
                    Some(IrTy::from_ty(Some(&constant.ty)))
                } else {
                    None
                }
            }
        };
        if ty.is_none() {
            dpanic!(
                "Unexpected Error: cannot get data type of an operand {:?}",
                oper
            )
        }
        return ty.unwrap();
    }
    fn get_ty_from_id(&self, id: &u32) -> Option<IrTy> {
        self.vars.get(id).cloned()
    }
    fn get_local_id(&self, oper: &dyn Id) -> u32 {
        match oper.id() {
            Some(&r) => r,
            None => dpanic!("Constants have no id reference"),
        }
    }
    // TODO: Finish this function calling utility
    fn fun_call(&mut self, term: &Terminator) -> Option<u32> {
        let mut tmp = None;
        if let Terminator::Call {
            fun, args, dest, ..
        } = term
        {
            let mut line = String::new();
            let ty_op = self.get_ty_from_id(dest);
            if ty_op.is_none() {
                dpanic!(
                    "Unexpected Error: cannot get data type of an operand {:?}",
                    dest
                )
            }
            let ty = ty_op.unwrap();
            if !ty.is_void() {
                let _tmp = self.tmp();
                line += &format!("%_{} = ", _tmp);
                tmp = Some(_tmp)
            }
            line += &format!("call {} ", ty.to_ir());
            line += &format!("@{}(", self.eval_fn_name(fun.clone()));
            let len = args.len();
            for (i, arg) in args.iter().enumerate() {
                let arg = Value::oper(arg);
                let ty = self.get_ty(&arg);
                let tmp = self.load(&arg.to_place());
                line += &format!("{} %_{}", ty.to_ir(), tmp);
                if i != len - 1 {
                    line += ", "
                }
            }
            line += ")";
            self.line(&line);
        }
        tmp
    }
    pub fn collect(&self) -> String {
        let mut result = String::new();
        for line in self.lines.clone() {
            result += &(line + "\n");
        }
        result
    }
    fn add_entrypoint(&mut self, main: &str) {
        self.line("define void @_start() {");
        self.indent();
        self.line(&format!("call void @{}()", main));
        self.line("call void @exit()");
        self.line("unreachable");
        self.unindent();
        self.line("}");

        // self.line("define void @main() {");
        // self.line("ret void");
        // self.line("}");
    }
    fn add_helpers(&mut self) {
        // Add @asm helper for syscalls
        self.line("define private void @asm(i64 %rax, i64 %rdi, ptr %rsi, i64 %rdx) {");
        self.indent();
        self.line("call void asm sideeffect \"syscall\", \"{rax},{rdi},{rsi},{rdx},~{rcx},~{r11},~{memory}\"( i64 %rax,");
        self.line("i64 %rdi,");
        self.line("ptr %rsi,");
        self.line("i64 %rdx");
        self.line(")");
        self.line("ret void");
        self.unindent();
        self.line("}");

        // Add exit syscall
        self.line("define private void @exit() {");
        self.indent();
        self.line("%null = inttoptr i64 zeroinitializer to ptr");
        self.line("call void @asm(i64 60, i64 0, ptr %null, i64 0)");
        self.line("ret void");
        self.unindent();
        self.line("}");

        self.line("define private i64 @strlen(ptr %buf) {");
        self.indent();
        self.line("entry:");
        self.indent();
        self.line("%ptr_i = alloca i64, align 8");
        self.line("store i64 0, ptr %ptr_i");
        self.line("br label %bb0");
        self.unindent();
        self.line("bb0:");
        self.indent();
        self.line("%i = load i64, ptr %ptr_i");
        self.line("%c = getelementptr inbounds i8, ptr %buf, i64 %i");
        self.line("%ch = load i8, ptr %c");
        self.line("%cond = icmp eq i8 %ch, 0");
        self.line("br i1 %cond, label %bb2, label %bb1");
        self.unindent();
        self.line("bb1:");
        self.indent();
        self.line("atomicrmw add ptr %ptr_i, i64 1 acquire");
        self.line("br label %bb0");
        self.unindent();
        self.line("bb2:");
        self.indent();
        self.line("ret i64 %i");
        self.unindent();
        self.unindent();
        self.line("}");

        self.line("define private void @print(ptr %buf) {");
        self.indent();
        self.line("%len = call i64 @strlen(ptr %buf)");
        self.line("call void @asm(i64 1, i64 1, ptr %buf, i64 %len)");
        self.line("ret void");
        self.unindent();
        self.line("}");
    }
    pub fn compile(&self, output: &str) -> Result<(), ()> {
        let opt = Command::new("opt")
            .arg(if cfg!(is_release) {
                "-O2"
            } else {
                "-p=mem2reg"
            })
            .arg("-S")
            .arg("-o")
            .arg(format!("{}-optimized.ll", output))
            .arg("--")
            .stdin(Stdio::piped())
            .spawn();
        if opt.is_err() {
            return Err(());
        }
        if let Some(mut stdin) = opt.unwrap().stdin.take() {
            let ir = self.collect();
            let buf = ir.as_bytes();
            if stdin.write_all(buf).is_err() {
                return Err(());
            }
        }
        let llc_child = Command::new("llc")
            .arg(format!("{}-optimized.ll", output))
            .arg("-o")
            .arg(format!("{}.s", output))
            .spawn();
        if llc_child.is_err() {
            return Err(());
        }
        if let Some(mut stdin) = llc_child.unwrap().stdin.take() {
            let ir = self.collect();
            let buf = ir.as_bytes();
            if stdin.write_all(buf).is_err() {
                return Err(());
            }
        }
        let llmc_child = Command::new("llvm-mc")
            .arg("--filetype=obj")
            .arg(format!("{}.s", output))
            .arg("-o")
            .arg(format!("{}.o", output))
            .spawn();
        if llmc_child.is_err() {
            return Err(());
        }
        let lld_child = Command::new("ld.lld")
            .arg(if cfg!(is_release) { "--strip-all" } else { "" })
            .arg(format!("{}.o", output))
            .arg("-o")
            .arg(format!("{}", output))
            .spawn();
        if lld_child.is_err() {
            return Err(());
        }

        Ok(())
    }
}
