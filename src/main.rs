use std::env;

use env_logger::{Builder, Env};

use crate::{
    analyzer::Analyzer,
    ir::LlvmIr,
    mir::Mir,
    parser::Parser,
    util::{overwrite_file, read_file},
};

pub mod analyzer;
// mod cg;
mod ir;
mod lexer;
mod mir;
pub mod parser;
pub mod util;

// TODO: Fix it
// fn syscall<>(num: u64, arg1: A1, arg2: A2, arg3: A3) -> String {
//     let mut _asm = String::new();
//     _asm += &format!("mov   rdi, {}\n", arg1);
//     _asm += &format!("mov   rsi, {}\n", arg2);
//     _asm += &format!("mov   rdx, {}\n", arg3);
//     _asm
// }

fn main() {
    #[cfg(not(is_release))]
    let default_level = "trace";

    #[cfg(is_release)]
    let default_level = "error";

    Builder::from_env(Env::default().default_filter_or(default_level)).init();

    let args: Vec<String> = env::args().collect();
    let filename = args[1].as_str();
    let content = read_file(filename);

    let mut parser = Parser::new(&content);
    let mut node = &mut Box::new(parser.parse());
    let mut analyzer = Analyzer::new();
    analyzer.scope_check(node);
    let mut mir = Mir::new();
    mir.build(&mut node, analyzer.tables);
    let mut ir = LlvmIr::new(mir.fns.clone());
    ir.build();
    let ir_text = ir.collect();
    // let mut cg = Memory::new(analyzer.tables);
    // cg.emit(node);
    // let ins = cg.get_instructions();
    let node_struct = format!("Node: {:#?}", node);

    let file_splits = filename.split('.');
    let path = String::from(
        file_splits
            .clone()
            .take(file_splits.count() - 1)
            .collect::<Vec<&str>>()
            .concat(),
    );
    let mut name = String::from(".");
    name.push_str(&path);
    let mut node_file = name.clone();
    node_file.push_str(".z.node");
    let mut opcode_file = name.clone();
    opcode_file.push_str(".z.opcodes");
    let mut mir_file = name.clone();
    mir_file.push_str(".z.mir");
    let mut ir_file = name.clone();
    ir_file.push_str(".z.ll");

    match overwrite_file(&node_file, node_struct) {
        Ok(()) => {}
        Err(e) => dpanic!("FS Error: {:?}", e),
    }
    match overwrite_file(&mir_file, format!("{:#?}", mir)) {
        Ok(()) => {}
        Err(e) => dpanic!("FS Error: {:?}", e),
    }
    match overwrite_file(&ir_file, format!("{}", ir_text)) {
        Ok(()) => {}
        Err(e) => dpanic!("FS Error: {:?}", e),
    }
    ir.compile(&name);
    // match overwrite_file(&opcode_file, format!("{:#?}", ins)) {
    //     Ok(()) => {}
    //     Err(e) => panic!("FS Error: {:?}", e),
    // }

    // let mut toknizer = Tokenizer::new(line);
    // println!("token: {:#?}", toknizer.next_token());
    // println!("token: {:#?}", toknizer.next_token());
    // println!("token: {:#?}", toknizer.next_token());
    // println!("token: {:#?}", toknizer.next_token());
    // println!("token: {:#?}", toknizer.next_token());
    // println!("token: {:#?}", toknizer.next_token());
}
