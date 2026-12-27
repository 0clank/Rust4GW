//! `mcp simulate` and `mcp playable` alone, small enough for a browser: `simulation MAP [OPTIONS]`, with the same options, and
//! `simulation playable`. It is compiled to WebAssembly, and `tools/build-editor` gives it the files that it reads. See `docs/hosting.md`.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let home = Path::new(".");
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let told = if arguments == ["playable"] {
        gw_simulate::maps(home)
    } else {
        gw_simulate::Options::read(arguments.into_iter())
            .ok_or_else(|| "simulation MAP [OPTIONS], as for mcp simulate, or playable".to_owned())
            .and_then(|options| gw_simulate::run(home, &options))
    };
    match told {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}
