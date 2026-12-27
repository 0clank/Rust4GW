//! Skills that raise or lower attributes, and those that become another skill, by their names like in [`super::rare_effects`].

use gw_core::range;
use gw_record::world::Effect;
use gw_sim::fight::{Attributes, Deed, Does, Gives, OnlyIf, SkillKind, To, When, Which};

use super::effects::Reader;
use super::words;

const FAST_CASTING: &str = "Fast Casting";
const RITUALIST: &[&str] = &[
    "Channeling Magic",
    "Communing",
    "Restoration Magic",
    "Spawning Power",
];
const WEAPONS: &[&str] = &[
    "Axe Mastery",
    "Dagger Mastery",
    "Hammer Mastery",
    "Marksmanship",
    "Scythe Mastery",
    "Spear Mastery",
    "Swordsmanship",
];
const ELEMENTS: &[&str] = &["Air Magic", "Earth Magic", "Fire Magic", "Water Magic"];

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_changed_skills(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.clone();
        match effect.what.as_str() {
            "ranks" => self.ranks(&name, effect),
            "copy_skill" => self.copies(&name, effect),
            _ => self.with_ranks(&name, effect),
        }
    }

    fn ranks(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.number(&effect.amount)? as i32;
        let ranks = if effect.less { -points } else { points };
        let lasts = self.while_of(effect);
        let to = match effect.to.as_deref() {
            Some("self") => To::Own,
            _ => To::Target,
        };
        let of = effect.of.as_deref()?;
        match (name, of) {
            // https://wiki.guildwars.com/wiki/Ritual_Lord: only for skills, not for what Spawning Power does besides that
            ("Ritual Lord", _) => {
                let gives = Gives::MoreRanksOfSkills(Attributes::These(RITUALIST), ranks);
                self.gives_to(To::Own, lasts, gives);
                self.holds_back(To::Own, lasts, 1, When::UsesSkill);
            }
            ("Glyph of Elemental Power", _) => {
                let gives = Gives::MoreRanks(Attributes::These(ELEMENTS), ranks);
                self.gives_to(To::Own, lasts, gives);
                self.holds_back(To::Own, lasts, 10, When::Uses(Which::Spells));
            }
            (_, "all attributes" | "the foe's attributes" | "your attributes") => {
                self.gives_to(to, lasts, Gives::MoreRanks(Attributes::All, ranks));
            }
            (_, "weapon attributes") => {
                self.gives_to(
                    to,
                    lasts,
                    Gives::MoreRanks(Attributes::These(WEAPONS), ranks),
                );
            }
            _ if effect.only_if.is_none() => {
                let names = words::attributes(of);
                if names.is_empty() {
                    return None;
                }
                for name in names {
                    self.gives_to(to, lasts, Gives::MoreRanks(Attributes::One(name), ranks));
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn with_ranks(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let lasts = self.while_of(effect);
        let text = effect.text.as_deref().unwrap_or_default();
        match (name, effect.what.as_str()) {
            ("Master of Magic", "other") if text.starts_with("all elemental") => {
                let rank = self.points(effect)?;
                let gives = Gives::SetRanks(Attributes::These(ELEMENTS), rank);
                self.gives_to(To::Own, lasts, gives);
            }
            ("Wail of Doom", "other") => {
                self.gives_to(To::Target, lasts, Gives::SetRanks(Attributes::All, 0));
            }
            // Said by "for your next skill" of the ranks
            ("Ritual Lord", "faster_recharge") => {
                let which = Which::Kind(SkillKind::Ritual);
                self.gives_to(
                    To::Own,
                    lasts,
                    Gives::FasterRecharge(which, self.points(effect)?),
                );
            }
            ("Ritual Lord", "recharge_skills") => {
                let ready = Deed::new(Does::Recharge(Which::This, 100), To::Own);
                let ritual = When::Uses(Which::Kind(SkillKind::Ritual));
                self.does_when(To::Own, self.own_time(), ritual, ready);
            }
            ("Heroic Refrain", "other") => {
                let anew = Deed::new(Does::Renew(lasts), To::Holder);
                self.does_when(To::Target, lasts, When::ShoutEnds, anew);
            }
            ("Symbols of Inspiration", "other") => {
                self.gives_to(To::Own, lasts, Gives::GoesBy(Which::Elite, FAST_CASTING));
            }
            // It says so in the numbers of the game too
            ("Shadow Theft", "other") => {}
            // Said by "next spell" of what it copies
            ("Arcane Echo", "ends") => {}
            _ => return None,
        }
        Some(())
    }

    fn copies(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let lasts = self.while_of(effect);
        match name {
            "Echo" => self.gives_to(To::Own, lasts, Gives::CopiesNext(Which::All, lasts)),
            "Arcane Echo" => {
                self.gives_to(To::Own, lasts, Gives::CopiesNext(Which::Spells, lasts));
            }
            "Simple Thievery" => {
                self.does_now_if(Does::CopyStopped(lasts), To::Target, OnlyIf::Interrupted);
            }
            "Symbols of Inspiration" => {
                self.does_now(Does::CopyElite(lasts), To::Target);
            }
            "Monkey See, Monkey Do" => {
                let range = range::exact::EARSHOT;
                self.does_now(Does::CopyInUse { range, lasts }, To::Own);
            }
            "Tengu's Mimicry" => {
                // The game has the time: 20 s
                let lasts = std::time::Duration::from_secs(20);
                self.gives_to(To::Own, lasts, Gives::RepeatsHeard);
            }
            _ => return None,
        }
        Some(())
    }
}
