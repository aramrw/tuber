use clap::Parser;
use clap::Subcommand;
use miette::GraphicalTheme;
use paperc::{Compiler, PaperParser, VM, lex};
use std::fs;
use std::path::PathBuf;

// The `#[command(...)]` attributes configure the top-level CLI.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct PaperCompilerArgs {
    /// Path to the .ppr file to lex
    #[arg(short, long)]
    file: PathBuf,

    // 2. Add a field for the subcommand. It should be an `Option<T>` where T is your subcommand enum.
    // The `#[command(subcommand)]` attribute tells clap to look for a subcommand here.
    #[command(subcommand)]
    command: Option<DebugCmds>,
}

// 3. The enum for subcommands. It must derive Subcommand and Debug.
// Each variant of the enum represents a subcommand.
#[derive(Subcommand, Debug)]
pub enum DebugCmds {
    /// Log the AST and compiled bytecode
    AstDebugPrint,
    CompiledByteCode,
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

    let input = fs::read_to_string(&args.file).map_err(|e| {
        miette::miette!(
            "Failed to read file {}: {}",
            args.file.display(),
            e.to_string()
        )
    })?;

    let tokens = lex(&input)?;
    let mut parser = PaperParser::new(&tokens);
    let program = parser.parse_program()?;

    // --- SOLUTION ---
    // Use `if let` to handle the case where a subcommand IS provided.
    // The `else` block will only run if NO subcommand is provided.
    if let Some(command) = args.command {
        // A subcommand was passed, so we only perform the debug action.
        match command {
            DebugCmds::AstDebugPrint => {
                println!("AST: {:#?}\n", program);
            }
            DebugCmds::CompiledByteCode => {
                let compiler = Compiler::new();
                let chunk = compiler
                    .compile(program)
                    .map_err(|e| miette::miette!("Compilation error: {}", e))?;
                println!("Compiled Bytecode: {:#?}\n", chunk);
            }
        }
    } else {
        // No subcommand was passed, so perform the default action.
        let compiler = Compiler::new();
        let chunk = compiler
            .compile(program)
            .map_err(|e| miette::miette!("Compilation error: {}", e))?;

        let mut vm = VM::new(chunk);
        vm.run()
            .map_err(|e| miette::miette!("Runtime error: {}", e))?;
    }

    Ok(())
}
