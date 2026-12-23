//! Reads skill bars and skills.

use gw_core::{Error, Member, Result, Skill, SkillId, Skillbar};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};
use crate::structures::{Raw, skill, skillbar};

impl<M: Memory> GameClient<M> {
    // GWA2.au3: GetSkillbar
    pub(crate) fn read_skillbar(&self, of: Member) -> Result<Skillbar> {
        let player = self.read_player_id()?;
        let (what, agent, of_hero) = match of {
            Member::Player => ("the skill bar".to_owned(), player, false),
            Member::Hero(hero) => (
                format!("the skill bar of hero {}", hero.number()),
                self.read_hero_agent(hero)?,
                true,
            ),
        };
        let count = self.hero_count().map_err(unreadable(&what))?;
        let first = self
            .memory
            .follow(self.addresses.base_pointer, &[0, 0x18, 0x2C, 0x6F0, 0])
            .map_err(unreadable(&what))?;

        // The bars of the player and the own heroes, in any order
        for index in 0..=count {
            let address = first.wrapping_add(index * skillbar::SIZE as u32);
            let mut raw = Raw([0; skillbar::SIZE]);
            match self.memory.read(address, &mut raw.0) {
                Ok(()) if raw.owner() == agent => {
                    let timer = self.skill_timer().map_err(unreadable("the skill timer"))?;
                    return Ok(raw.skillbar(timer, of_hero));
                }
                // The heroes of other players are counted too, but have no bar
                Ok(()) | Err(MemoryError::Read { .. }) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err(Error::Unreadable(format!("{what}: it is not there")))
    }

    /// The time in which the game measures the recharge of skills.
    // GWA2.au3: GetSkillTimer. It reads the value of the game only once
    fn skill_timer(&self) -> MemoryResult<u32> {
        let offset = self.memory.read_u32(self.addresses.skill_timer)?;
        Ok((self.tick_count)().wrapping_add(offset))
    }

    // GWA2.au3: GetSkillByID
    pub(crate) fn read_skill(&self, id: SkillId) -> Result<Skill> {
        let missing = |why: &str| Error::Unreadable(format!("skill {id}: {why}"));
        let address =
            id.0.checked_mul(skill::STRIDE)
                .and_then(|offset| self.addresses.skill_base.checked_add(offset))
                .ok_or_else(|| missing("there is no such skill"))?;
        let mut raw = Raw([0; skill::SIZE_USED]);
        self.memory
            .read(address, &mut raw.0)
            .map_err(unreadable(format!("skill {id}")))?;
        let skill = raw.skill().ok_or_else(|| missing("its times are wrong"))?;
        if skill.id != id {
            return Err(missing(&format!("skill {} is in its place", skill.id)));
        }
        Ok(skill)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testing::{FakeGame, put};
    use gw_core::{AgentId, Game, HeroId, HeroIndex, Profession, SkillSlot};

    const HERO: AgentId = AgentId(3);

    fn hero(index: u8) -> Member {
        Member::Hero(HeroIndex::new(index).unwrap())
    }

    /// A bar as `$SKILLBAR_STRUCT_TEMPLATE` has it: skill 101 in slot 1 up to 108 in slot 8.
    fn bar(owner: AgentId) -> Vec<u8> {
        let mut bar = vec![0; 0xBC];
        put(&mut bar, 0, owner.0.to_le_bytes());
        for slot in 0..8u32 {
            put(
                &mut bar,
                16 + 20 * slot as usize,
                (101 + slot).to_le_bytes(),
            );
        }
        bar
    }

    #[test]
    fn slot_1_is_the_first_of_the_game() {
        let game = FakeGame::new();
        let mut bar = bar(FakeGame::PLAYER);
        // Adrenaline of slot 1, and slot 8 is empty
        put(&mut bar, 4, 75u32.to_le_bytes());
        put(&mut bar, 156, [0; 4]);
        game.set_skillbars(&bar);

        let bar = game.client().skillbar(Member::Player).unwrap();
        let slot = |slot| bar.slot(SkillSlot::new(slot).unwrap());
        assert_eq!(slot(1).skill, Some(SkillId(101)));
        assert_eq!(slot(1).adrenaline, 75);
        assert_eq!(slot(2).adrenaline, 0);
        assert_eq!(slot(7).skill, Some(SkillId(107)));
        assert_eq!(slot(8).skill, None);
    }

    #[test]
    fn a_skill_recharges_until_the_game_clears_the_time() {
        let game = FakeGame::new();
        // The tick count is 0xFFFF_FF00 and the game adds 0x200, so that it is 0x100 in the time of the game
        game.set(FakeGame::SKILL_TIMER, 0x200);
        let mut bar = bar(FakeGame::PLAYER);
        for (slot, recharge) in [(1, 0x101u32), (2, 0x100), (3, 0xFF)] {
            put(&mut bar, 12 + 20 * slot, recharge.to_le_bytes());
        }
        game.set_skillbars(&bar);

        let bar = game.client().skillbar(Member::Player).unwrap();
        let recharged = bar.slots.map(|slot| slot.recharged);
        // The last one is over, but IsSkillRecharged of the original only knows 0 and exactly now
        assert_eq!(recharged[..4], [true, false, true, false]);
    }

    #[test]
    fn a_hero_has_its_own_bar_with_slots_switched_off() {
        let game = FakeGame::new();
        game.set_heroes(&[(AgentId(4), HeroId(4)), (HERO, HeroId(11))]);
        let mut of_hero = bar(HERO);
        // Slots 1 and 4
        put(&mut of_hero, 164, 0b1001u32.to_le_bytes());
        put(&mut of_hero, 16, 500u32.to_le_bytes());
        game.set_skillbars(&[bar(FakeGame::PLAYER), of_hero].concat());

        let client = game.client();
        let bar = client.skillbar(hero(2)).unwrap();
        assert_eq!(bar.slots[0].skill, Some(SkillId(500)));
        let disabled = bar.slots.map(|slot| slot.disabled);
        assert_eq!(disabled[..5], [true, false, false, true, false]);

        // Another player's hero is in the party, but its bar is not there. Nor is there a third hero
        assert!(client.skillbar(hero(1)).unwrap_err().is_passing());
        assert!(client.skillbar(hero(3)).unwrap_err().is_passing());
    }

    #[test]
    fn a_hero_without_an_agent_does_not_get_an_empty_bar() {
        let game = FakeGame::new();
        game.set_heroes(&[(AgentId(0), HeroId(4))]);
        game.set_skillbars(&[bar(FakeGame::PLAYER), vec![0; 0xBC]].concat());
        assert!(game.client().skillbar(hero(1)).unwrap_err().is_passing());
    }

    /// The 0xA4 bytes of a skill, as `$SKILL_STRUCT_TEMPLATE` begins.
    fn skill(id: u32, energy: u8) -> Vec<u8> {
        let mut skill = vec![0; 0xA4];
        put(&mut skill, 0, id.to_le_bytes());
        put(&mut skill, 20, 2u32.to_le_bytes());
        put(&mut skill, 48, [3]);
        put(&mut skill, 36, 8u32.to_le_bytes());
        put(&mut skill, 40, [5, 0]);
        put(&mut skill, 53, [energy]);
        put(&mut skill, 56, 100u32.to_le_bytes());
        put(&mut skill, 60, 0.25f32.to_le_bytes());
        put(&mut skill, 64, 0.75f32.to_le_bytes());
        put(&mut skill, 76, 20u32.to_le_bytes());
        skill
    }

    #[test]
    fn skills_are_found_by_id() {
        let game = FakeGame::new();
        game.set_skills(&[skill(0, 0), skill(1, 5), skill(2, 10)].concat());
        let expected = Skill {
            id: SkillId(2),
            profession: Some(Profession::Mesmer),
            activation: Duration::from_millis(250),
            aftercast: Duration::from_millis(750),
            recharge: Duration::from_secs(20),
            energy: 10,
            adrenaline: 100,
            weapon: 8,
            combo: 3,
            combo_needed: 2,
        };
        assert_eq!(game.client().skill(SkillId(2)), Ok(expected));
    }

    #[test]
    fn energy_costs_11_and_12_mean_15_and_25() {
        let game = FakeGame::new();
        game.set_skills(&[skill(0, 11), skill(1, 12), skill(2, 1)].concat());
        let cost = |id| game.client().skill(SkillId(id)).unwrap().energy;
        assert_eq!([cost(0), cost(1), cost(2)], [15, 25, 1]);
    }

    #[test]
    fn what_is_no_skill_is_an_error() {
        let game = FakeGame::new();
        let mut broken = skill(1, 0);
        put(&mut broken, 60, f32::NAN.to_le_bytes());
        game.set_skills(&[skill(7, 5), broken].concat());
        let client = game.client();
        // Another one in its place, a time that is none, behind the table, and past the end of all addresses
        for id in [0, 1, 2, u32::MAX] {
            assert!(client.skill(SkillId(id)).is_err(), "{id}");
        }
    }
}
