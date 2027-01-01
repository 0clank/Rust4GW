//! How much a kind of foe heals others and hurts, from all recordings of fights.

use std::collections::HashMap;
use std::sync::LazyLock;

use gw_core::{ModelId, Profession};

const LIST: &str = include_str!("foes_in_fights.txt");

static BY_MODEL: LazyLock<HashMap<ModelId, InFights>> = LazyLock::new(|| {
    let lines = LIST.lines().filter_map(|line| line.split_once(' '));
    let known = lines.filter(|(model, _)| *model != USUAL);
    let read = known.filter_map(|(model, rest)| Some((ModelId(model.parse().ok()?), read(rest)?)));
    read.collect()
});

static BY_PROFESSION: LazyLock<HashMap<(Profession, bool), InFights>> = LazyLock::new(|| {
    let usual = LIST.lines().filter_map(|line| line.strip_prefix(USUAL));
    let read = usual.filter_map(|line| {
        let (name, rest) = line.trim_start().split_once(' ')?;
        let profession = Profession::ALL
            .into_iter()
            .find(|it| it.name().eq_ignore_ascii_case(name))?;
        let boss = rest.strip_prefix("boss ");
        Some(((profession, boss.is_some()), read(boss.unwrap_or(rest))?))
    });
    read.collect()
});

/// The lines of the list that are about a profession begin with it.
const USUAL: &str = "0";

/// Points of health for each second in a fight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InFights {
    /// What it gives to other foes.
    pub heals: f32,
    pub hurts_party: f32,
    /// What it takes from spirits and minions of the party.
    pub hurts_summoned: f32,
}

/// What is usual for its profession if this kind was never recorded. Nothing if that is not known either.
pub fn in_fights(model: ModelId, profession: Option<Profession>, is_boss: bool) -> InFights {
    let usual = |is_boss| BY_PROFESSION.get(&(profession?, is_boss));
    let known = BY_MODEL.get(&model).or_else(|| usual(is_boss));
    // No boss of every profession was recorded
    let known = known.or_else(|| usual(false));
    known.copied().unwrap_or_default()
}

fn read(numbers: &str) -> Option<InFights> {
    let mut numbers = numbers.split(' ').map(|it| it.parse().ok());
    Some(InFights {
        heals: numbers.next()??,
        hurts_party: numbers.next()??,
        hurts_summoned: numbers.next()??,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNKNOWN: ModelId = ModelId(60_000);

    fn did(heals: f32, hurts_party: f32, hurts_summoned: f32) -> InFights {
        InFights {
            heals,
            hurts_party,
            hurts_summoned,
        }
    }

    /// A line that cannot be read would be left out without a word.
    #[test]
    fn every_line_is_read() {
        let lines = LIST.lines().filter(|line| !line.starts_with('#')).count();
        assert_eq!(BY_MODEL.len() + BY_PROFESSION.len(), lines);
    }

    #[test]
    fn a_recorded_kind_counts_before_its_profession() {
        let monk = Some(Profession::Monk);
        assert_eq!(in_fights(ModelId(4244), monk, false), did(54.0, 1.0, 4.0));
        assert_eq!(in_fights(UNKNOWN, monk, false), did(18.0, 6.0, 18.0));
        assert_eq!(in_fights(UNKNOWN, None, false), did(0.0, 0.0, 0.0));
    }

    #[test]
    fn bosses_are_like_others_of_their_profession_only_if_none_was_recorded() {
        let usual = |profession, is_boss| in_fights(UNKNOWN, Some(profession), is_boss);
        assert_eq!(usual(Profession::Warrior, true), did(0.0, 10.0, 34.0));
        assert_eq!(usual(Profession::Dervish, true), did(0.0, 8.0, 31.0));
    }
}
