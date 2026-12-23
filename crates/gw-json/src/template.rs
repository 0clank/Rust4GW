//! Skill template codes, as the game shows and takes them.

use gw_core::{Profession, SkillId};
use gw_data::AttributeId;

/// What a template code says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub primary: Profession,
    pub secondary: Option<Profession>,
    /// Attributes and their ranks, without runes.
    pub attributes: Vec<(AttributeId, u32)>,
    /// `None` for an empty slot.
    pub skills: [Option<SkillId>; 8],
}

/// Reads a template code, or says why it is not one.
// GWA2.au3: LoadSkillTemplate. It takes a code that ends too early, with empty skills for what is missing. No code in BotsHub
// does, so here it is a mistake: a part was not copied.
pub fn read(code: &str) -> Result<Template, String> {
    let mut bits = Bits::new(code)?;
    if bits.take(4)? != 14 {
        return Err("it is not a skill template".into());
    }
    let _version = bits.take(4)?;
    let size = bits.take(2)? * 2 + 4;
    let primary = profession(bits.take(size)?)?.ok_or("it has no profession")?;
    let secondary = profession(bits.take(size)?)?;
    let count = bits.take(4)?;
    let size = bits.take(4)? + 4;
    let mut attributes = Vec::new();
    for _ in 0..count {
        attributes.push((AttributeId(bits.take(size)?), bits.take(4)?));
    }
    let size = bits.take(4)? + 8;
    let mut skills = [None; 8];
    for skill in &mut skills {
        *skill = Some(bits.take(size)?).filter(|id| *id != 0).map(SkillId);
    }
    Ok(Template {
        primary,
        secondary,
        attributes,
        skills,
    })
}

/// The code of a template, as the game writes it.
// GWA2.au3: LoadSkillTemplate, the other way round
pub fn write(template: &Template) -> String {
    let mut bits = Vec::new();
    let mut put = |count: u32, number: u32| {
        bits.extend((0..count).map(|bit| number >> bit & 1 == 1));
    };
    // How many bits the largest number needs, but not fewer than the sizes can say
    let size = |largest: u32, least: u32| (32 - largest.leading_zeros()).max(least);
    put(4, 14);
    put(4, 0);
    // All professions fit into 4 bits
    put(2, 0);
    put(4, template.primary as u32);
    put(4, template.secondary.map_or(0, |it| it as u32));
    // The game sorts them by number
    let mut attributes = template.attributes.clone();
    attributes.retain(|(_, rank)| *rank > 0);
    attributes.sort();
    let largest = attributes.iter().map(|(id, _)| id.0).max().unwrap_or(0);
    let bits_of_one = size(largest, 4);
    put(4, attributes.len() as u32);
    put(4, bits_of_one - 4);
    for (id, rank) in attributes {
        put(bits_of_one, id.0);
        put(4, rank);
    }
    let skills = template.skills.map(|skill| skill.map_or(0, |id| id.0));
    let bits_of_one = size(skills.into_iter().max().unwrap_or(0), 8);
    put(4, bits_of_one - 8);
    for skill in skills {
        put(bits_of_one, skill);
    }
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let letter = |bits: &[bool]| {
        let set = bits.iter().enumerate().filter(|(_, is_set)| **is_set);
        LETTERS[set.map(|(bit, _)| 1 << bit).sum::<usize>()] as char
    };
    bits.chunks(6).map(letter).collect()
}

fn profession(id: u32) -> Result<Option<Profession>, String> {
    match Profession::from_id(id) {
        None if id != 0 => Err(format!("there is no profession {id}")),
        profession => Ok(profession),
    }
}

/// The bits of a code. Every character holds six, the lowest first, and so does every number.
struct Bits(std::vec::IntoIter<bool>);

impl Bits {
    // Utils.au3: Base64ToBin64
    fn new(code: &str) -> Result<Self, String> {
        let mut bits = Vec::new();
        for character in code.chars() {
            let value = match character {
                'A'..='Z' => character as u32 - 'A' as u32,
                'a'..='z' => character as u32 - 'a' as u32 + 26,
                '0'..='9' => character as u32 - '0' as u32 + 52,
                '+' => 62,
                '/' => 63,
                _ => return Err(format!("{character:?} cannot be part of it")),
            };
            bits.extend((0..6).map(|bit| value >> bit & 1 == 1));
        }
        Ok(Self(bits.into_iter()))
    }

    // Utils.au3: Bin64ToDec
    fn take(&mut self, count: u32) -> Result<u32, String> {
        (0..count).try_fold(0, |number, bit| {
            let set = self.0.next().ok_or("its end is missing")?;
            Ok(number | u32::from(set) << bit)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_data::{ATTRIBUTES, SKILLS};

    // JadeBrotherhood.au3: JB_HERO_SKILLBAR is for General Morgahn, and the BROTHERHOOD constants name its first skills
    #[test]
    fn reads_professions_attributes_and_skills() {
        let template = read("OQijEqmMKODbe8O2Efjrx0bWMA").unwrap();
        assert_eq!(template.primary, Profession::Paragon);
        assert_eq!(template.secondary, Some(Profession::Ritualist));
        let attribute = |name| ATTRIBUTES.id(name).unwrap();
        assert_eq!(
            template.attributes,
            [
                (attribute("RESTORATION_MAGIC"), 10),
                (attribute("COMMAND"), 12),
                (attribute("LEADERSHIP"), 8)
            ]
        );
        let skills = [
            "VOCAL_WAS_SOGOLON",
            "INCOMING",
            "FALL_BACK",
            "ENDURING_HARMONY",
            "MAKE_HASTE",
        ];
        assert_eq!(template.skills[..5], skills.map(|name| SKILLS.id(name)));
    }

    #[test]
    fn a_slot_can_be_empty() {
        let template = read("OAOiQyg8EMJnzTAAAAAAAAAA").unwrap();
        assert!(template.skills[2].is_some());
        assert_eq!(template.skills[3..], [None; 5]);
    }

    // Codes that the game made: JadeBrotherhood.au3 and Warden.au3
    #[test]
    fn writes_the_same_code_as_the_game() {
        for code in ["OQijEqmMKODbe8O2Efjrx0bWMA", "OQMT844QZqe4ualIXsvgmcHUeAA"] {
            let written = write(&read(code).unwrap());
            // The game can add letters that say nothing
            assert_eq!(code.trim_end_matches('A'), written.trim_end_matches('A'));
            assert_eq!(read(&written), read(code));
        }
    }

    #[test]
    fn says_what_is_wrong_with_a_code() {
        let reason = |code| read(code).unwrap_err();
        assert_eq!(reason(""), "its end is missing");
        assert_eq!(reason("OQijEqmMKODbe8O2Efjr"), "its end is missing");
        assert_eq!(
            reason("OQij EqmMKODbe8O2Efjrx0bWMA"),
            "' ' cannot be part of it"
        );
        // The first four bits are the kind of template
        assert_eq!(
            reason("PQijEqmMKODbe8O2Efjrx0bWMA"),
            "it is not a skill template"
        );
        // O is type 14, A and A no profession at all
        assert_eq!(reason("OAAAAAAAAAAAAAAAAAAAAAAA"), "it has no profession");
        // The profession is in bits 10 to 13: 11 for w, and 01 for C, make 11
        assert_eq!(
            reason("OwCAAAAAAAAAAAAAAAAAAAAA"),
            "there is no profession 11"
        );
    }
}
