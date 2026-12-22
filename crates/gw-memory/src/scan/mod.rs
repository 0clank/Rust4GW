//! Finds the addresses in the game by byte patterns and assertion texts.
//!
//! The original lets code run inside of the game for this. Here the program is read and searched from outside: nothing in the
//! game changes.

mod addresses;
mod image;
mod pattern;
mod steps;
mod table;

#[cfg(test)]
mod tests;

pub use addresses::{Address, CommandAddresses, Missing, ReadingAddresses};

use crate::{Memory, MemoryError};
use addresses::Resolver;
use table::{Code, PATTERNS};

/// What was found in a game client. The addresses are valid until it is closed.
#[derive(Clone, Debug)]
pub struct Scan {
    /// The error names everything that is missing for reading.
    pub reading: Result<ReadingAddresses, MemoryError>,
    pub commands: CommandAddresses,
    /// Everything that was not found, to see what a game update has changed. Empty if all is well.
    pub missing: Vec<Missing>,
}

/// Searches the program that is loaded at `module_base`, the address of the module `Gw.exe`.
///
/// Fails only if the program cannot be searched at all. What was not found is in the result.
// GWA2_Assembly.au3: InitializeGameClientForGWA2, up to MapScanResultsToLabels
pub fn scan(memory: &dyn Memory, module_base: u32) -> Result<Scan, MemoryError> {
    let sections = image::sections(memory, module_base)?;
    let constants = match sections.constants {
        Some(range) => image::load(memory, range)?,
        None => Vec::new(),
    };
    let find_text = |text: &str| {
        pattern::find_text(&constants, text)
            .ok_or_else(|| format!("the game does not contain the text \"{text}\""))
    };
    let codes: Vec<Result<Vec<u8>, String>> = PATTERNS
        .iter()
        .map(|pattern| match pattern.code {
            Code::Bytes(hex) => {
                pattern::parse(hex).ok_or_else(|| "the pattern is not hexadecimal".to_owned())
            }
            Code::Assertion { file, message } => {
                Ok(pattern::assertion(find_text(file)?, find_text(message)?))
            }
        })
        .collect();

    let code = image::load(memory, sections.code)?;
    // An empty pattern is never found
    let wanted: Vec<_> = codes
        .iter()
        .map(|code| code.clone().unwrap_or_default())
        .collect();
    let places = PATTERNS
        .iter()
        .zip(codes)
        .zip(pattern::find_all(&code, &wanted))
        .map(|((pattern, code), place)| {
            let place = match (code, place) {
                (Err(reason), _) => Err(MemoryError::PatternNotFound(format!(
                    "{} ({reason})",
                    pattern.name
                ))),
                (_, None) => Err(MemoryError::PatternNotFound(pattern.name.to_owned())),
                (_, Some(place)) => Ok(place.wrapping_add_signed(pattern.offset)),
            };
            (pattern.name, place)
        })
        .collect();

    let mut resolver = Resolver::new(memory, places);
    let reading = resolver.reading();
    let commands = resolver.commands();
    let missing = resolver.into_missing();
    if missing
        .iter()
        .any(|missing| missing.reason == MemoryError::ProcessClosed)
    {
        return Err(MemoryError::ProcessClosed);
    }
    Ok(Scan {
        reading,
        commands,
        missing,
    })
}
