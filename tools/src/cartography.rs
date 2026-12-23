//! Converts the squares of the world map that can be uncovered.

use crate::autoit::{parse_number, split};

pub const SOURCE: &str = "lib/Cartography-Data.au3";
/// Path inside `crates/gw-data`.
pub const TARGET: &str = "src/generated/cartography.rs";

/// Hexadecimal digits per line.
const LINE: usize = 96;

struct Mask {
    continent: i64,
    /// First column, first row, width and height.
    place: [i64; 4],
    bits: String,
}

/// The file for `gw-data`, with the licence of the data.
pub fn convert(source: &str) -> Result<String, String> {
    let mut text = String::from(
        "// Made by `cargo run -p gw-tools -- cartography` from lib/Cartography-Data.au3. Do not edit.\n//\n",
    );
    text += &licence(source)?;
    text += "\nuse gw_core::Continent;\n\nuse crate::cartography::Mask;\n\n";
    text += "#[rustfmt::skip]\npub(crate) static MASKS: &[Mask] = &[\n";
    for mask in masks(source)? {
        let [column, row, width, height] = mask.place;
        text += &format!(
            "    Mask {{\n        continent: Continent({}),\n        first_column: {column},\n        first_row: {row},\n        width: {width},\n        height: {height},\n        bits: \"\\\n",
            mask.continent
        );
        for start in (0..mask.bits.len()).step_by(LINE) {
            let end = (start + LINE).min(mask.bits.len());
            text += &format!("            {}\\\n", &mask.bits[start..end]);
        }
        text += "        \",\n    },\n";
    }
    text += "];\n";
    Ok(text)
}

/// The comment at the top, which has to stay with the data.
fn licence(source: &str) -> Result<String, String> {
    let comment = source
        .lines()
        .skip_while(|line| !line.starts_with("#CS"))
        .skip(1)
        .take_while(|line| !line.starts_with("#CE"));
    let lines = comment.map(|line| format!("//{}\n", line.trim_start_matches(';').trim_end()));
    let text: String = lines.collect();
    if text.contains("Copyright") && text.contains("Permission is hereby granted") {
        Ok(text)
    } else {
        Err(format!("{SOURCE}: the licence is not where it was"))
    }
}

/// Each `Case` of the function `CartographyMaskData`.
fn masks(source: &str) -> Result<Vec<Mask>, String> {
    let mut masks = Vec::new();
    let mut continent = None;
    let mut bits = String::new();
    for line in source.lines().map(str::trim) {
        if let Some(number) = line.strip_prefix("Case ") {
            continent = parse_number(number);
            bits.clear();
        } else if let Some(part) = line.strip_prefix("$bits &= '") {
            bits += part.trim_end_matches('\'');
        } else if line.starts_with("Local $mask") {
            let problem = || format!("{SOURCE}: not understood: {line}");
            let list = line.split_once("= [").and_then(|(_, list)| {
                let numbers = split(list).into_iter().take(4);
                numbers.map(parse_number).collect::<Option<Vec<_>>>()
            });
            let place = list.and_then(|list| <[i64; 4]>::try_from(list).ok());
            let place = place.ok_or_else(problem)?;
            let bytes = (place[2] * place[3] + 7) / 8;
            if bits.len() as i64 != 2 * bytes || !bits.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!(
                    "{SOURCE}: {} digits for {} x {} squares",
                    bits.len(),
                    place[2],
                    place[3]
                ));
            }
            masks.push(Mask {
                continent: continent.ok_or_else(problem)?,
                place,
                bits: bits.clone(),
            });
        }
    }
    if masks.is_empty() {
        return Err(format!("{SOURCE}: nothing found"));
    }
    Ok(masks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_that_is_cut_off_is_refused() {
        let source = |bits: &str| {
            format!(
                "#CS =\n; Copyright, Permission is hereby granted\n#CE\n\tCase 2\n\t\t$bits &= '{bits}'\n\t\tLocal $mask2[] = [1, 2, 9, 2, Binary($bits)]"
            )
        };
        assert!(convert(&source("0102FF")).unwrap().contains("0102FF"));
        assert!(convert(&source("0102")).unwrap_err().contains("4 digits"));
        assert!(convert(&source("0102FX")).is_err());
        // Without the licence it must not be copied
        assert!(convert(&source("0102FF").replace("Copyright", "")).is_err());
    }
}
