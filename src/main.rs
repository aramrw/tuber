use clap::Parser;
use paper::{lex, PaperParser, Compiler, VM};
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the .ppr file to lex
    #[arg(short, long)]
    file: PathBuf,
}

fn main() -> miette::Result<()> {
    let args = Args::parse();

    let input = fs::read_to_string(&args.file)
        .map_err(|e| miette::miette!("Failed to read file {}: {}", args.file.display(), e.to_string()))?;

    let tokens = lex(&input)?;
    let mut parser = PaperParser::new(&tokens);
    let program = parser.parse_program()?;

    println!("AST: {:#?}\\n", program);

    let compiler = Compiler::new();
    let chunk = compiler.compile(program).map_err(|e| miette::miette!("Compilation error: {}", e))?;

    println!("Compiled Bytecode: {:#?}\\n", chunk);

    let mut vm = VM::new(chunk);
    vm.run().map_err(|e| miette::miette!("Runtime error: {}", e))?;

    Ok(())
}