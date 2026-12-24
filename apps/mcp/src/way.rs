//! Shows the way on foot from one map to another.

use std::fmt::Write as _;
use std::time::SystemTime;

use gw_core::MapId;
use gw_data::{connections, maps};

/// The map with this number or name. Names are taken as in the bots, and as the game shows them.
pub fn map(text: &str) -> Result<MapId, String> {
    if let Ok(number) = text.parse() {
        return Ok(MapId(number));
    }
    let letters = text.chars().filter(|letter| *letter != '\'');
    let name: String = letters
        .map(|letter| match letter {
            ' ' | '-' => '_',
            letter => letter.to_ascii_uppercase(),
        })
        .collect();
    let found = maps::by_name(&name, SystemTime::now());
    found.ok_or_else(|| format!("there is no map {text:?}"))
}

/// The exits to go through, one in each line.
pub fn describe(from: &str, to: &str) -> Result<String, String> {
    let (from, to) = (map(from)?, map(to)?);
    let (start, end) = (name(from), name(to));
    let way = connections::way(from, None, to, &[])
        .ok_or_else(|| format!("no way on foot is known from {start} to {end}"))?;
    let mut out = format!("{} exits from {start} to {end}\n", way.len());
    for exit in way {
        let (from, to, at) = (name(exit.from), name(exit.to), exit.at);
        let _ = writeln!(out, "  {from}: at {}, {} to {to}", at.x, at.y);
    }
    Ok(out)
}

fn name(map: MapId) -> String {
    let name = maps::display_name(map).unwrap_or("Map");
    format!("{name} ({})", map.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_is_shown_by_names_or_numbers() {
        // From connections.txt of gw-data
        let expected = "2 exits from Aspenwood Gate Luxon (389) to Breaker Hollow (278)
  Aspenwood Gate Luxon (389): at -5478, 13710 to Mount Qinkai (200)
  Mount Qinkai (200): at 16890, -2126 to Breaker Hollow (278)
";
        assert_eq!(describe("389", "Breaker Hollow").unwrap(), expected);
        assert_eq!(describe("ASPENWOOD_GATE_LUXON", "278").unwrap(), expected);
        assert!(describe("389", "Nowhere").is_err());
        // On another continent
        assert!(describe("389", "81").is_err());
    }
}
