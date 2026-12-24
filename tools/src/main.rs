//! `cargo run -p gw-tools -- skills` writes the numbers of the skills for `gw-sim`, from `data/skills.json`. With `--check`
//! nothing is changed, and it fails if the file is out of date.

mod skills;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["skills"] => run(false),
        ["skills", "--check"] => run(true),
        _ => Err("Usage: gw-tools skills [--check]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(check: bool) -> Result<(), String> {
    let source = repository().join(skills::SOURCE);
    let text = fs::read_to_string(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    let text = skills::convert(&text)?;
    let target = repository().join("crates/gw-sim").join(skills::TARGET);
    if fs::read_to_string(&target).is_ok_and(|now| now == text) {
        println!("The file is up to date.");
        return Ok(());
    }
    if check {
        return Err("Out of date. Run without --check.".into());
    }
    fs::write(&target, text).map_err(|e| format!("{}: {e}", target.display()))?;
    println!("Written: {}", skills::TARGET);
    Ok(())
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}
