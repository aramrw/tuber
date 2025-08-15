use clap::Parser;
use miette::GraphicalTheme;
use paperc::{lex, Compiler, PaperParser, SourceContext, VM, SOURCE_CONTEXT}; // Updated imports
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

    // Set the global source context for miette error reporting
    *SOURCE_CONTEXT.write() = Some(SourceContext {
        file_name: file_name.to_string(),
        source: input.clone(),
    });

    let file_name_str = file_name.to_string();
    let tokens = lex(&input, &file_name_str)?;
    let mut parser = PaperParser::new(&tokens);
    let program = parser.parse_program()?;
    //// e// println! ("Main: Program before compilation: {program:?}", program = program);

    let compiler = Compiler::new(&input, &file_name_str);
    let (function, heap) = compiler.compile(program)?;

    let mut vm = VM::new(function.into(), heap);
    vm.run()?; 

    Ok(())
}
