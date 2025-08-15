use miette::GraphicalTheme;
use paperc::{lex, Compiler, DebugLvl, PaperParser, SourceContext, CLI, SOURCE_CONTEXT, VM}; // Updated imports
use std::fs;

fn main() -> miette::Result<()> {
    miette::set_hook(Box::new(|_| {
        Box::new(
            miette::MietteHandlerOpts::new()
                .graphical_theme(GraphicalTheme::default())
                .build(),
        )
    }))?;
    let file_name = CLI.file.to_string_lossy();

    let input = fs::read_to_string(&CLI.file).map_err(|e| {
        miette::miette!(
            "Failed to read file {}: {}",
            CLI.file.display(),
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

    if let Some(lvl) = CLI.debug_lvl {
        match lvl {
            DebugLvl::Verbose => {
                println!("--- TOKEN STREAM ---");
                for (token, span) in &tokens {
                    println!("[{:?}] --> {:?} ", span.offset(), token);
                }
                println!("--- END TOKEN STREAM ---\n");
            }
        }
    }

    let mut parser = PaperParser::new(&tokens);
    let program = parser.parse_program()?;
    //// e// println! ("Main: Program before compilation: {program:?}", program = program);

    let compiler = Compiler::new(&input, &file_name_str);
    let (function, heap) = compiler.compile(program)?;

    let mut vm = VM::new(function.into(), heap);
    vm.run()?;

    Ok(())
}
