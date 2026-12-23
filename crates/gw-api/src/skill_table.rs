//! Reads all that the game knows about its skills, for looking at builds.

use gw_core::{Error, Result, SkillDetails, SkillId, SkillScaling, range};
use gw_memory::Memory;

use crate::GameClient;
use crate::client::unreadable;
use crate::structures::{Raw, skill};

// GWA2_Assembly.au3: $SKILL_STRUCT_TEMPLATE
mod details {
    pub const CAMPAIGN: usize = 8;
    pub const TYPE: usize = 12;
    pub const SPECIAL: usize = 16;
    pub const COMBO_REQ: usize = 20;
    pub const INFLICTS_CONDITION: usize = 24;
    pub const CONDITION: usize = 28;
    pub const EFFECT_FLAG: usize = 32;
    pub const ATTRIBUTE: usize = 41;
    pub const TITLE: usize = 42;
    pub const PVP_ID: usize = 44;
    pub const COMBO: usize = 48;
    pub const TARGET: usize = 49;
    pub const OVERCAST: usize = 52;
    pub const HEALTH_COST: usize = 54;
    pub const DURATION_0: usize = 68;
    pub const DURATION_15: usize = 72;

    // The template is 8 bytes longer than the distance from one skill to the next, so one of its fields after Recharge is too
    // large. Most likely `Unknown5[4]`: with 2 bytes for each instead of 4 everything fits. The original never uses what comes
    // after it, so nothing there shows whether this is right. `has_sensible_areas` looks at the values.
    pub const TOO_LONG: usize = 8;
    pub const SCALE_0: usize = 100 - TOO_LONG;
    pub const SCALE_15: usize = 104 - TOO_LONG;
    pub const BONUS_SCALE_0: usize = 108 - TOO_LONG;
    pub const BONUS_SCALE_15: usize = 112 - TOO_LONG;
    pub const AOE_RANGE: usize = 116 - TOO_LONG;

    /// In `Special`: the overcast is one. Seen in the game: 25 skills have this bit and an overcast of 5 or 10. Most others have
    /// 99 there, also those that cause none.
    pub const SPECIAL_OVERCAST: u32 = 1;

    /// Up to the last field used.
    pub const SIZE: usize = AOE_RANGE + 4;
}

impl<M: Memory> GameClient<M> {
    /// Everything about these skills. Those that the game does not have are left out.
    pub fn skill_table(&self, ids: impl IntoIterator<Item = SkillId>) -> Result<Vec<SkillDetails>> {
        let mut table = Vec::new();
        for id in ids {
            match self.read_skill_details(id) {
                Ok(details) => table.push(details),
                Err(Error::GameClosed) => return Err(Error::GameClosed),
                Err(_) => {}
            }
        }
        if table.is_empty() {
            return Err(Error::Unreadable("the table of skills".to_owned()));
        }
        if !has_sensible_areas(&table) {
            for details in &mut table {
                details.scaling = None;
            }
        }
        Ok(table)
    }

    fn read_skill_details(&self, id: SkillId) -> Result<SkillDetails> {
        // Also makes sure that this skill is there
        let known = self.read_skill(id)?;
        // GWA2.au3: GetSkillByID
        let address = self.addresses.skill_base.wrapping_add(id.0 * skill::STRIDE);
        let mut raw = Raw([0; details::SIZE]);
        self.memory
            .read(address, &mut raw.0)
            .map_err(unreadable(format!("skill {id}")))?;
        let both = |at_0, at_15| (raw.u32(at_0), raw.u32(at_15));
        let special = raw.u32(details::SPECIAL);
        Ok(SkillDetails {
            skill: known,
            campaign: raw.u32(details::CAMPAIGN),
            kind: raw.u32(details::TYPE),
            special,
            combo: raw.u8(details::COMBO),
            combo_needs: raw.u32(details::COMBO_REQ),
            inflicts: raw.u32(details::INFLICTS_CONDITION),
            condition: raw.u32(details::CONDITION),
            effects: raw.u32(details::EFFECT_FLAG),
            attribute: raw.u8(details::ATTRIBUTE),
            title: raw.u16(details::TITLE),
            pvp: raw.u32(details::PVP_ID),
            target: raw.u8(details::TARGET),
            overcast: match special & details::SPECIAL_OVERCAST {
                0 => 0,
                _ => raw.u8(details::OVERCAST),
            },
            sacrifice: raw.u8(details::HEALTH_COST),
            duration: both(details::DURATION_0, details::DURATION_15),
            scaling: Some(SkillScaling {
                scale: both(details::SCALE_0, details::SCALE_15),
                bonus: both(details::BONUS_SCALE_0, details::BONUS_SCALE_15),
                area: raw.f32(details::AOE_RANGE),
            }),
        })
    }
}

/// Whether the areas are distances. If they are read from the wrong place, they are something else. A few odd skills of monsters
/// are no reason to give up all.
fn has_sensible_areas(table: &[SkillDetails]) -> bool {
    let areas = || table.iter().filter_map(|it| it.scaling).map(|it| it.area);
    let odd = areas().filter(|area| *area != 0.0 && !(1.0..=range::COMPASS).contains(area));
    odd.count() * 20 <= table.len() && areas().any(|area| area >= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structures::tests::{check, end};
    use crate::testing::{FakeGame, put};

    // Copied from GWA2_Assembly.au3
    const TEMPLATE: &str = "long ID;long Unknown1;long campaign;long Type;\
        long Special;long ComboReq;long InflictsCondition;long Condition;\
        long EffectFlag;long WeaponReq;byte Profession;byte Attribute;\
        short Title;long PvPID;byte Combo;byte Target;byte unknown3;byte EquipType;\
        byte Overcast;byte EnergyCost;byte HealthCost;byte unknown4;\
        dword Adrenaline;float Activation;float Aftercast;\
        long Duration0;long Duration15;long Recharge;\
        long Unknown5[4];dword SkillArguments;\
        long Scale0;long Scale15;long BonusScale0;long BonusScale15;\
        float AoERange;float ConstEffect;\
        dword caster_overhead_animation_ID;dword caster_body_animation_ID;\
        dword target_body_animation_ID;dword target_overhead_animation_ID;\
        dword projectile_animation_1_ID;dword projectile_animation_2_ID;\
        dword icon_file_ID_HD;dword icon_file_ID;dword icon_file_ID_2;\
        dword name;dword concise;dword description;";

    #[test]
    fn the_fields_are_where_the_original_has_them() {
        check(
            TEMPLATE,
            &[
                ("campaign", details::CAMPAIGN),
                ("Type", details::TYPE),
                ("Special", details::SPECIAL),
                ("ComboReq", details::COMBO_REQ),
                ("InflictsCondition", details::INFLICTS_CONDITION),
                ("Condition", details::CONDITION),
                ("EffectFlag", details::EFFECT_FLAG),
                ("Attribute", details::ATTRIBUTE),
                ("Title", details::TITLE),
                ("PvPID", details::PVP_ID),
                ("Combo", details::COMBO),
                ("Target", details::TARGET),
                ("Overcast", details::OVERCAST),
                ("HealthCost", details::HEALTH_COST),
                ("Duration0", details::DURATION_0),
                ("Duration15", details::DURATION_15),
                ("Scale0", details::SCALE_0 + details::TOO_LONG),
                ("Scale15", details::SCALE_15 + details::TOO_LONG),
                ("BonusScale0", details::BONUS_SCALE_0 + details::TOO_LONG),
                ("BonusScale15", details::BONUS_SCALE_15 + details::TOO_LONG),
                ("AoERange", details::AOE_RANGE + details::TOO_LONG),
            ],
        );
        assert_eq!(end(TEMPLATE) - details::TOO_LONG, skill::STRIDE as usize);
    }

    fn table(skills: &[&[(usize, [u8; 4])]]) -> Vec<u8> {
        let mut table = Vec::new();
        for (id, fields) in skills.iter().enumerate() {
            let mut skill = vec![0; 0xA4];
            put(&mut skill, 0, (id as u32).to_le_bytes());
            for (offset, value) in *fields {
                put(&mut skill, *offset, *value);
            }
            table.extend(skill);
        }
        table
    }

    #[test]
    fn a_skill_has_its_values_at_the_ranks_0_and_15() {
        let game = FakeGame::new();
        let fire = [
            // Profession, attribute and title
            (40, [6, 10, 0, 0]),
            // Overcast, energy and health
            (52, [0, 12, 17, 0]),
            (68, 3u32.to_le_bytes()),
            (72, 8u32.to_le_bytes()),
            (92, 20u32.to_le_bytes()),
            (96, 95u32.to_le_bytes()),
            (108, 240f32.to_le_bytes()),
        ];
        game.set_skills(&table(&[&[], &fire]));
        // The game has no skill 2
        let table = game.client().skill_table([1, 2].map(SkillId)).unwrap();
        assert_eq!(table.len(), 1);
        let fire = &table[0];
        assert_eq!(
            (fire.attribute, fire.sacrifice, fire.skill.energy),
            (10, 17, 25)
        );
        assert_eq!(fire.duration, (3, 8));
        let scaling = fire.scaling.unwrap();
        assert_eq!((scaling.scale, scaling.area), ((20, 95), 240.0));
    }

    #[test]
    fn overcast_only_counts_if_the_skill_causes_some() {
        let game = FakeGame::new();
        // As read in the game: Flare, and a skill with overcast
        let flare = [(52, [99, 5, 0, 0])];
        let other = [(16, 1u32.to_le_bytes()), (52, [10, 5, 0, 0])];
        game.set_skills(&table(&[&[], &flare, &other]));
        let table = game.client().skill_table([1, 2].map(SkillId)).unwrap();
        assert_eq!([table[0].overcast, table[1].overcast], [0, 10]);
    }

    #[test]
    fn scaling_from_the_wrong_place_is_left_out() {
        let game = FakeGame::new();
        // A small whole number where the area is expected, and the area where the template has it
        let fire = [(108, 20u32.to_le_bytes()), (116, 240f32.to_le_bytes())];
        game.set_skills(&table(&[&[], &fire]));
        let table = game.client().skill_table([SkillId(1)]).unwrap();
        assert_eq!(table[0].scaling, None);
    }
}
