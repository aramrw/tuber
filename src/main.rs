use clap::Parser;
use paper::{lex, PaperParser, Program};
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
        .map_err(|e| miette::miette!("Failed to read file {}: {}", args.file.display(), e))?;

    let tokens = lex(&input)?;
    let mut parser = PaperParser::new(&tokens);
    let program = parser.parse_program()?;

    println!("AST: {:#?}", program);

    Ok(())
}
