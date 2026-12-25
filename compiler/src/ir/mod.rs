use std::{
    io::Write,
    process::{Command, Stdio},
};

use rand::distr::{Alphanumeric, SampleString};

use crate::{ir::types::IrTy, mir::types::body::Fun};
mod types;

pub struct LlvmIr<'a> {
    fns: Vec<Fun<'a>>,
    lines: Vec<String>,
    current: usize,
    width: usize,
    sub: String,
}
const INDENT_SIZE: usize = 2;

<<<<<<< Updated upstream
impl<'a> LlvmIr<'a> {
    pub fn new(fns: Vec<Fun<'a>>) -> Self {
=======
<<<<<<< Updated upstream
impl<'a> LlvmIr {
=======
impl LlvmIr {
>>>>>>> Stashed changes
    pub fn new(fns: Vec<Fun>) -> Self {
>>>>>>> Stashed changes
        Self {
            fns,
            lines: vec![String::new()],
            current: 0,
            width: 0,
            sub: Alphanumeric.sample_string(&mut rand::rng(), 3),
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
        if text.ends_with("{") {
            self.width += INDENT_SIZE;
        } else if text.starts_with("}") && self.width != 0 {
            self.width -= INDENT_SIZE;
        }
        self.lines[self.current] += &(" ".repeat(self.width) + text);
    }
    pub fn build(&mut self) {
        self.add_helpers();
        self.add_entrypoint("main");
        for fun in self.fns.clone() {
            self.eval_fn(&fun);
        }
        //
    }
    fn eval_fn(&mut self, fun: &Fun<'a>) {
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
        let ret_ty = IrTy::from_ty(fun.sig.ty.clone());
    }
    fn eval_fn_name(&mut self, name: String) -> String {
        String::new()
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
        self.line(&format!("call void @{}()", main));
        self.line("call void @exit()");
        self.line("unreachable");
        self.line("}");

        // self.line("define void @main() {");
        // self.line("ret void");
        // self.line("}");
    }
    fn add_helpers(&mut self) {
        // Add @asm helper for syscalls
        self.line("define private void @asm(i64 %rax, i64 %rdi, ptr %rsi, i64 %rdx) {");
        self.line("call void asm sideeffect \"syscall\", \"{rax},{rdi},{rsi},{rdx},~{rcx},~{r11},~{memory}\"( i64 %rax,");
        self.line("i64 %rdi,");
        self.line("ptr %rsi,");
        self.line("i64 %rdx");
        self.line(")");
        self.line("ret void");
        self.line("}");

        // Add exit syscall
        self.line("define private void @exit() {");
        self.line("%null = inttoptr i64 zeroinitializer to ptr");
        self.line("call void @asm(i64 60, i64 0, ptr %null, i64 0)");
        self.line("ret void");
        self.line("}");
    }
    pub fn compile(&self, output: &str) -> Result<(), ()> {
        let mut llc_child = Command::new("llc")
            .arg("-o")
            .arg(format!("{}.s", output))
            .arg("-")
            .stdin(Stdio::piped())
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
