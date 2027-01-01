//! Skill trainers, and which skills the player has learned.

use gw_core::{DialogId, Error, Profession, Result, SkillBook, SkillId};

use super::{TALK_RANGE, World};
use crate::unit::Role;

/// The answer to a trainer that asks for a skill, with its ID in the lower half.
// Py4GW_Reforged: Py4GWCoreLib/py4gwcorelib_src/Utils.py, SKILL_DIALOG_MASK
const LEARN: u32 = 0x0A00;
/// Gold for the first ones. All others cost 1000.
// https://wiki.guildwars.com/wiki/Skill_trainer
const PRICES: [u32; 20] = [
    50, 60, 70, 80, 90, 100, 125, 150, 175, 200, 250, 300, 350, 400, 475, 550, 625, 700, 800, 900,
];

impl World {
    fn trainer(&self) -> &[SkillId] {
        let npc = self.talking_to.and_then(|npc| self.find(npc));
        let npc = npc.filter(|&npc| self.units[0].distance_to(&self.units[npc]) <= TALK_RANGE);
        match npc.map(|npc| &self.units[npc].role) {
            Some(Role::Npc { teaches, .. }) => teaches,
            _ => &[],
        }
    }

    /// True if the answer asked for a skill, whether the character got it or not.
    pub(super) fn is_lesson(&mut self, dialog: DialogId) -> bool {
        if dialog.0 >> 16 != LEARN {
            return false;
        }
        let skill = SkillId(dialog.0 & 0xFFFF);
        let is_taught = self.trainer().contains(&skill);
        if let Some(book) = &mut self.skill_book
            && is_taught
            && !book.knows(skill)
            && let Some(points) = book.points.checked_sub(1)
        {
            let bought = book.earned.saturating_sub(book.points) as usize;
            let price = PRICES.get(bought).copied().unwrap_or(1_000);
            if let Some(gold) = self.gold.carried.checked_sub(price) {
                self.gold.carried = gold;
                book.points = points;
                book.add(skill);
            }
        }
        true
    }

    /// What is not learned stays off the bar of the player.
    pub(super) fn knows(&self, skill: SkillId) -> bool {
        let book = self.skill_book.as_ref();
        book.is_none_or(|book| book.knows(skill))
    }

    /// The character learns a skill, as for a quest.
    pub fn learn(&mut self, skill: SkillId) {
        if let Some(book) = &mut self.skill_book {
            book.add(skill);
        }
    }

    /// The player gets its second profession, as for the quest about it.
    pub fn choose_second_profession(&mut self, second: Profession) {
        self.character.secondary = Some(second);
        self.units[0].agent.secondary = Some(second);
    }

    pub(crate) fn read_skill_book(&self) -> Result<SkillBook> {
        self.check_loaded(None)?;
        let unknown = || Error::Unreadable("the learned skills".to_owned());
        self.skill_book.clone().ok_or_else(unknown)
    }

    pub(crate) fn read_taught_skills(&self) -> Result<Vec<SkillId>> {
        self.check_loaded(None)?;
        Ok(self.trainer().to_vec())
    }
}
