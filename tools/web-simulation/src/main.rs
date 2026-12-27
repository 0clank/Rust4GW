//! `mcp simulate` alone, small enough for a browser: `simulation MAP [OPTIONS]`, with the same options. It is compiled to WebAssembly, and
//! the page of `tools/build-editor` gives it the files that it reads. See `docs/hosting.md`.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let options = gw_simulate::Options::read(std::env::args().skip(1));
    let played = options
        .ok_or_else(|| "simulation MAP [OPTIONS], as for mcp simulate".to_owned())
        .and_then(|options| gw_simulate::run(Path::new("."), &options));
    match played {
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
