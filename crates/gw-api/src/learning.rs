//! Skills of the character itself: which it has learned, and learning others from a trainer.
// Not in the original, which only plays characters that have all their skills

use std::time::Duration;

use gw_core::{Command, DialogId, Error, Result, Session, SkillBook, SkillId};
use gw_memory::Memory;

use crate::GameClient;
use crate::builds::comes_true;
use crate::client::{MemoryResult, unreadable};
use crate::wait::{read_patiently, try_send};

// From the public headers of GWCA, as Py4GW_Reforged_Native has them: include/GW/context/world.h, learnable_character_skills,
// unlocked_character_skills, current_skill_points and total_earned_skill_points
const TAUGHT: u32 = 0x700;
const KNOWN: u32 = 0x710;
const POINTS: u32 = 0x7A8;
const EARNED: u32 = 0x7B0;
/// From the address of a list to the number of its entries.
const COUNT: u32 = 8;

/// More than this means that what was read is not the number.
const MOST_WORDS: u32 = 256;
const MOST_TAUGHT: u32 = 2_000;

/// A skill trainer answers to this with the ID of a skill in it.
// Py4GW_Reforged: Py4GWCoreLib/py4gwcorelib_src/Utils.py, SKILL_DIALOG_MASK
const LEARN: u32 = 0x0A00_0000;

const LIMIT: Duration = Duration::from_secs(3);
const ATTEMPTS: u32 = 2;

impl<M: Memory> GameClient<M> {
    pub(crate) fn read_skill_book(&self) -> Result<SkillBook> {
        let what = "the learned skills";
        let known = self.read_bits(KNOWN, MOST_WORDS, what)?;
        // Every character begins with some
        if known.iter().all(|word| *word == 0) {
            return Err(Error::Unreadable(what.to_owned()));
        }
        let number = |offset| self.read_chain(&[0, 0x18, 0x2C, offset]);
        let read = || -> MemoryResult<_> { Ok((number(POINTS)?, number(EARNED)?)) };
        let (points, earned) = read().map_err(unreadable("the skill points"))?;
        Ok(SkillBook {
            known,
            points,
            earned,
        })
    }

    /// The game keeps them after the talk.
    pub(crate) fn read_taught_skills(&self) -> Result<Vec<SkillId>> {
        self.check_loaded()?;
        let what = "the skills of the trainer";
        let number = |offset| self.read_chain(&[0, 0x18, 0x2C, offset]);
        let read = || -> MemoryResult<_> { Ok((number(TAUGHT)?, number(TAUGHT + COUNT)?)) };
        let (address, count) = read().map_err(unreadable(what))?;
        if count > MOST_TAUGHT || (count > 0 && address == 0) {
            return Err(Error::Unreadable(format!(
                "{what}: {count} at {address:#x}"
            )));
        }
        let skills = self.read_list::<1>(address, count as usize);
        let skills = skills.map_err(unreadable(what))?;
        Ok(skills.into_iter().map(|[id]| SkillId(id)).collect())
    }
}

/// Gold for the next skill, after so many that were bought.
// https://wiki.guildwars.com/wiki/Skill_trainer
pub fn price_after(bought: u32) -> u32 {
    const PRICES: [u32; 20] = [
        50, 60, 70, 80, 90, 100, 125, 150, 175, 200, 250, 300, 350, 400, 475, 550, 625, 700, 800,
        900,
    ];
    PRICES.get(bought as usize).copied().unwrap_or(1_000)
}

/// What came of asking a trainer for a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "only `Done` means that the character knows it now"]
pub enum Learned {
    Done,
    /// The character has no skill point left.
    NoPoint,
    /// It costs so much, and the character would have less than it has to keep.
    TooExpensive(u32),
    /// This trainer does not teach it, or not to this character.
    NotTaught,
}

/// Learns a skill from the trainer whose window is open, unless the character would have less than `keep` gold after it. Does
/// nothing if the character knows it already.
pub fn learn_skill(session: &Session, skill: SkillId, keep: u32) -> Result<Learned> {
    for _ in 0..ATTEMPTS {
        // One that was learned late is not paid twice
        let book = read_patiently(session, || session.skill_book())?;
        if book.knows(skill) {
            return Ok(Learned::Done);
        }
        if book.points == 0 {
            return Ok(Learned::NoPoint);
        }
        // A signet of capture costs a point too, so it is the most that it can be
        let price = price_after(book.earned.saturating_sub(book.points));
        let carried = read_patiently(session, || session.gold())?.carried;
        if carried < price.saturating_add(keep) {
            return Ok(Learned::TooExpensive(price));
        }
        let taught = read_patiently(session, || session.taught_skills())?;
        if !taught.contains(&skill) {
            return Ok(Learned::NotTaught);
        }
        try_send(session, Command::Dialog(DialogId(LEARN | skill.0)))?;
        comes_true(session, LIMIT, || Ok(session.skill_book()?.knows(skill)))?;
    }
    let has_learned = read_patiently(session, || session.skill_book())?.knows(skill);
    match has_learned {
        true => Ok(Learned::Done),
        false => Err(Error::CommandLost(format!("learning skill {}", skill.0))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::{NpcFilter, find_npc, go_to_npc};
    use crate::testing::FakeGame;
    use crate::wait::tests::{count, play};
    use gw_core::{Game, Gold, MapId, Position};
    use gw_sim::{Map, Npc, Scenario, Sim};

    // GWA2_ID_Skills.au3: ID_HEALING_SIGNET, ID_SEVER_ARTERY, ID_GASH
    const HEALING_SIGNET: SkillId = SkillId(1);
    const SEVER_ARTERY: SkillId = SkillId(382);
    const GASH: SkillId = SkillId(384);

    /// In front of a trainer who teaches Gash, with the window open. The character has bought two skills already.
    fn school(points: u32, gold: u32) -> Sim {
        let trainer = Npc::at(50.0, 0.0).teaches([HEALING_SIGNET, GASH]);
        let sim = Scenario::new(Map::outpost(MapId(242), Position::default()).npc(trainer))
            .skill_book([HEALING_SIGNET, SEVER_ARTERY], points, points + 2)
            .gold(Gold {
                carried: gold,
                stored: 0,
            })
            .start();
        let session = play(&sim);
        let npc = find_npc(&session, &NpcFilter::default()).unwrap().unwrap();
        go_to_npc(&session, npc.id).unwrap();
        drop(session);
        sim
    }

    #[test]
    fn a_skill_costs_a_point_and_more_gold_each_time() {
        let sim = school(3, 1_000);
        let session = play(&sim);
        assert_eq!(learn_skill(&session, GASH, 0), Ok(Learned::Done));
        // The third one is 70, https://wiki.guildwars.com/wiki/Skill_trainer
        assert_eq!(session.gold().unwrap().carried, 930);
        let book = session.skill_book().unwrap();
        assert!(book.knows(GASH) && book.points == 2);
        // Not twice
        assert_eq!(learn_skill(&session, GASH, 0), Ok(Learned::Done));
        assert_eq!(session.gold().unwrap().carried, 930);
    }

    #[test]
    fn nothing_is_sent_without_points_or_gold_or_for_what_is_not_taught() {
        let is_answer = |command: &Command| matches!(command, Command::Dialog(_));
        for (points, gold, keep, skill, result) in [
            (0, 1_000, 0, GASH, Learned::NoPoint),
            (1, 69, 0, GASH, Learned::TooExpensive(70)),
            (1, 169, 100, GASH, Learned::TooExpensive(70)),
            (1, 1_000, 0, SkillId(385), Learned::NotTaught),
        ] {
            let sim = school(points, gold);
            assert_eq!(learn_skill(&play(&sim), skill, keep), Ok(result));
            assert_eq!(count(&sim, is_answer), 0);
        }
    }

    #[test]
    fn a_lost_question_is_asked_again() {
        let sim = school(1, 1_000);
        sim.world(|world| world.lose_next(1));
        assert_eq!(learn_skill(&play(&sim), GASH, 0), Ok(Learned::Done));
    }

    #[test]
    fn the_price_rises_to_1000() {
        // https://wiki.guildwars.com/wiki/Skill_trainer
        let prices = [0, 1, 6, 10, 14, 19, 20, 300].map(price_after);
        assert_eq!(prices, [50, 60, 125, 250, 475, 900, 1_000, 1_000]);
    }

    #[test]
    fn the_book_has_a_bit_for_each_skill() {
        let game = FakeGame::new();
        // Skills 1 and 382
        let (known, world) = (0x9_0000, FakeGame::WORLD);
        game.set(world + KNOWN, known);
        game.set(world + KNOWN + COUNT, 12);
        let mut words = [0u32; 12];
        words[0] = 1 << 1;
        words[11] = 1 << 30;
        game.add(known, &words.map(u32::to_le_bytes).concat());
        game.set(world + POINTS, 3);
        game.set(world + EARNED, 5);
        game.set(world + TAUGHT, 0xA_0000);
        game.set(world + TAUGHT + COUNT, 2);
        game.add(0xA_0000, &[384u32, 385].map(u32::to_le_bytes).concat());
        let book = game.client().skill_book().unwrap();
        assert!(book.knows(HEALING_SIGNET) && book.knows(SEVER_ARTERY));
        assert!(!book.knows(GASH) && !book.knows(SkillId(9_999)));
        assert_eq!((book.points, book.earned), (3, 5));
        assert_eq!(game.client().taught_skills(), Ok(vec![GASH, SkillId(385)]));
    }
}
