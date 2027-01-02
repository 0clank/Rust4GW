//! `mcp simulate`, `mcp campaign` and `mcp playable` alone, small enough for a browser: `simulation MAP [OPTIONS]`, with the same options,
//! `simulation campaign NAME [OPTIONS]` and `simulation playable`. `simulation campaign-maps NAME` tells which maps a campaign needs. It is compiled to WebAssembly, and `tools/website` gives it the files that it reads. See `docs/hosting.md`.

use std::path::Path;
use std::process::ExitCode;

use gw_simulate::campaign;

fn main() -> ExitCode {
    let home = Path::new(".");
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut words = arguments.iter().cloned();
    let told = match words.next().as_deref() {
        Some("playable") => gw_simulate::maps(home),
        Some("campaign-maps") => campaign::maps(home, &words.next().unwrap_or_default()),
        Some("campaign") => campaign::Options::read(words)
            .ok_or_else(|| "simulation campaign NAME [OPTIONS], as for mcp campaign".to_owned())
            .and_then(|options| campaign::run(home, &options)),
        _ => gw_simulate::Options::read(arguments.into_iter())
            .ok_or_else(|| "simulation MAP [OPTIONS], as for mcp simulate, or playable".to_owned())
            .and_then(|options| gw_simulate::run(home, &options)),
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
