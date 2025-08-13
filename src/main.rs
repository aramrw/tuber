// src/main.rs
use clap::Parser;
use miette::GraphicalTheme;
use paperc::{Compiler, PaperParser, VM, lex};
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct PaperCompilerArgs {
    /// Path to the .ppr file to lex
    #[arg(short, long, default_value = "main.p")]
    file: PathBuf,
}

fn main() -> miette::Result<()> {
    miette::set_hook(Box::new(|_| {
        Box::new(
            miette::MietteHandlerOpts::new()
                .graphical_theme(GraphicalTheme::default())
                .build(),
        )
    }))?;
    let args = PaperCompilerArgs::parse();
    let file_name = args.file.to_string_lossy();

    let input = fs::read_to_string(&args.file).map_err(|e| {
        miette::miette!(
            "Failed to read file {}: {}",
            args.file.display(),
            e.to_string()
        )
    })?;
    let tokens = lex(&input, &file_name)?;
    let mut parser = PaperParser::new(tokens.as_slice(), &input, &file_name);
    let program = parser.parse_program()?;

    // compile
    let compiler = Compiler::new();
    let chunk = compiler
        .compile(program)
        .map_err(|e| miette::miette!("Compilation error: {}", e))?;

    let mut vm = VM::new(chunk);
    vm.run()
        .map_err(|e| miette::miette!("Runtime error: {}", e))?;

    Ok(())
}
