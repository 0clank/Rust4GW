//! Layout of the structures of the game.
//!
//! AutoIt places the fields of a structure as C does: each begins at a multiple of its own size. The tests work the offsets out
//! again from the templates of the original.

use std::time::Duration;

use gw_core::{
    Agent, AgentId, AgentKind, Allegiance, ItemId, ModelId, Position, Profession, Skill, SkillId,
    Skillbar, SkillbarSlot, Strike,
};

/// Bytes of one structure. The offsets are constants of this file, and the tests read every one of them.
pub(crate) struct Raw<const SIZE: usize>(pub [u8; SIZE]);

impl<const SIZE: usize> Raw<SIZE> {
    pub fn bytes<const N: usize>(&self, offset: usize) -> [u8; N] {
        let mut bytes = [0; N];
        bytes.copy_from_slice(&self.0[offset..offset + N]);
        bytes
    }

    pub fn u8(&self, offset: usize) -> u8 {
        self.0[offset]
    }

    pub fn u16(&self, offset: usize) -> u16 {
        u16::from_le_bytes(self.bytes(offset))
    }

    pub fn u32(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.bytes(offset))
    }

    pub fn f32(&self, offset: usize) -> f32 {
        f32::from_le_bytes(self.bytes(offset))
    }
}

// GWA2_Assembly.au3: $AGENT_STRUCT_TEMPLATE
pub(crate) mod agent {
    pub const ID: usize = 44;
    pub const ROTATION_COS: usize = 80;
    pub const ROTATION_SIN: usize = 84;
    pub const X: usize = 116;
    pub const Y: usize = 120;
    pub const PLANE: usize = 124;
    pub const TYPE: usize = 156;
    pub const MOVE_X: usize = 160;
    pub const MOVE_Y: usize = 164;
    pub const OWNER: usize = 196;
    pub const ITEM_ID: usize = 200;
    pub const GADGET_ID: usize = 208;
    pub const ATTACK_SPEED: usize = 236;
    pub const ATTACK_SPEED_MODIFIER: usize = 240;
    pub const MODEL_ID: usize = 244;
    pub const PRIMARY: usize = 270;
    pub const SECONDARY: usize = 271;
    pub const LEVEL: usize = 272;
    pub const ENERGY_REGEN: usize = 280;
    pub const OVERCAST: usize = 284;
    pub const ENERGY_PERCENT: usize = 288;
    pub const MAX_ENERGY: usize = 292;
    pub const HEALTH_PIPS: usize = 300;
    pub const HEALTH_PERCENT: usize = 308;
    pub const MAX_HEALTH: usize = 312;
    pub const EFFECTS: usize = 316;
    pub const MODEL_STATE: usize = 344;
    pub const TYPE_MAP: usize = 348;
    pub const LOGIN_NUMBER: usize = 388;
    pub const ANIMATION_ID: usize = 400;
    pub const LAST_STRIKE: usize = 436;
    pub const ALLEGIANCE: usize = 437;
    pub const WEAPON_TYPE: usize = 438;
    pub const SKILL: usize = 440;
    pub const WEAPON_ITEM_ID: usize = 446;
    pub const OFFHAND_ITEM_ID: usize = 448;

    /// Up to the last field that every kind of agent has here.
    pub const SIZE_ANY: usize = GADGET_ID + 4;
    /// Up to the last field used. The structure goes on after it, and can reach into memory that cannot be read.
    pub const SIZE_LIVING: usize = SKILL + 2;
}

impl Raw<{ agent::SIZE_LIVING }> {
    /// `size` is how much of it could be read. `None` if that is not enough.
    ///
    /// Of chests, signposts and items only the first part is used: the fields after it are only known for living agents.
    pub fn agent(&self, size: usize) -> Option<Agent> {
        if size < agent::SIZE_ANY {
            return None;
        }
        let kind = AgentKind::from_id(self.u32(agent::TYPE));
        let position = Position::new(self.f32(agent::X), self.f32(agent::Y));
        let mut result = Agent::new(
            AgentId(self.u32(agent::ID)),
            kind,
            Allegiance::Other(0),
            position,
        );
        result.plane = self.u32(agent::PLANE);
        result.velocity = (self.f32(agent::MOVE_X), self.f32(agent::MOVE_Y));
        result.rotation = (self.f32(agent::ROTATION_COS), self.f32(agent::ROTATION_SIN));
        match kind {
            AgentKind::Item => {
                result.item = Some(ItemId(self.u32(agent::ITEM_ID)));
                // Utils-Storage.au3: GetCanPickUp
                result.owner = Some(AgentId(self.u32(agent::OWNER))).filter(|owner| owner.0 != 0);
            }
            AgentKind::Static => result.gadget = self.u32(agent::GADGET_ID),
            AgentKind::Living if size < agent::SIZE_LIVING => return None,
            AgentKind::Living => self.living(&mut result),
            AgentKind::Other(_) => {}
        }
        Some(result)
    }

    fn living(&self, result: &mut Agent) {
        let profession = |offset| Profession::from_id(u32::from(self.u8(offset)));
        result.allegiance = Allegiance::from_id(self.u8(agent::ALLEGIANCE));
        result.model = ModelId(u32::from(self.u16(agent::MODEL_ID)));
        result.primary = profession(agent::PRIMARY);
        result.secondary = profession(agent::SECONDARY);
        result.level = self.u8(agent::LEVEL);
        // The original never uses these five. What is no number is left out
        let number = |offset| Some(self.f32(offset)).filter(|it| it.is_finite());
        result.attack_time = number(agent::ATTACK_SPEED).unwrap_or_default();
        result.attack_factor = number(agent::ATTACK_SPEED_MODIFIER).unwrap_or_default();
        result.health_regeneration = number(agent::HEALTH_PIPS).unwrap_or_default();
        result.energy_regeneration = number(agent::ENERGY_REGEN).unwrap_or_default();
        result.overcast = number(agent::OVERCAST).unwrap_or_default();
        result.health = self.f32(agent::HEALTH_PERCENT);
        result.max_health = self.u32(agent::MAX_HEALTH);
        result.energy = self.f32(agent::ENERGY_PERCENT);
        result.max_energy = self.u32(agent::MAX_ENERGY);
        result.effects = self.u32(agent::EFFECTS);
        result.type_map = self.u32(agent::TYPE_MAP);
        result.model_state = self.u32(agent::MODEL_STATE);
        result.skill = used_skill(u32::from(self.u16(agent::SKILL)));
        result.animation = self.u32(agent::ANIMATION_ID);
        result.login_number = self.u32(agent::LOGIN_NUMBER);
        result.weapon_type = u32::from(self.u16(agent::WEAPON_TYPE));
        result.last_strike = Strike::from_id(self.u8(agent::LAST_STRIKE));
    }
}

fn used_skill(id: u32) -> Option<SkillId> {
    (id != 0).then_some(SkillId(id))
}

// GWA2_Assembly.au3: $SKILLBAR_STRUCT_TEMPLATE
pub(crate) mod skillbar {
    pub const AGENT_ID: usize = 0;
    /// The offsets of the first slot. The others follow, `SLOT_SIZE` apart.
    pub const ADRENALINE: usize = 4;
    pub const RECHARGE: usize = 12;
    pub const SKILL_ID: usize = 16;
    pub const SLOT_SIZE: usize = 20;
    pub const DISABLED: usize = 164;

    pub const SIZE: usize = 0xBC;
}

impl Raw<{ skillbar::SIZE }> {
    pub fn owner(&self) -> AgentId {
        AgentId(self.u32(skillbar::AGENT_ID))
    }

    /// `timer` is the time in which the game measures the recharge.
    pub fn skillbar(&self, timer: u32, of_hero: bool) -> Skillbar {
        let disabled = self.u32(skillbar::DISABLED);
        let mut slot = 0;
        let slots = [(); 8].map(|()| {
            let start = slot * skillbar::SLOT_SIZE;
            let recharge = self.u32(start + skillbar::RECHARGE);
            let result = SkillbarSlot {
                skill: used_skill(self.u32(start + skillbar::SKILL_ID)),
                // GWA2.au3: IsSkillRecharged. As there, a time that has passed does not count
                recharged: recharge == 0 || recharge == timer,
                adrenaline: self.u32(start + skillbar::ADRENALINE),
                // GWA2.au3: GetIsHeroSkillSlotDisabled
                disabled: of_hero && disabled & (1 << slot) != 0,
            };
            slot += 1;
            result
        });
        Skillbar { slots }
    }
}

// GWA2_Assembly.au3: $SKILL_STRUCT_TEMPLATE
pub(crate) mod skill {
    pub const ID: usize = 0;
    pub const COMBO_REQ: usize = 20;
    pub const WEAPON_REQ: usize = 36;
    pub const PROFESSION: usize = 40;
    pub const COMBO: usize = 48;
    pub const ENERGY_COST: usize = 53;
    pub const ADRENALINE: usize = 56;
    pub const ACTIVATION: usize = 60;
    pub const AFTERCAST: usize = 64;
    pub const RECHARGE: usize = 76;

    /// Up to the last field used.
    pub const SIZE_USED: usize = RECHARGE + 4;
    /// From one skill to the next in the table.
    // GWA2.au3: GetSkillByID
    pub const STRIDE: u32 = 0xA4;
}

impl Raw<{ skill::SIZE_USED }> {
    /// `None` if a time in it makes no sense.
    pub fn skill(&self) -> Option<Skill> {
        let seconds = |offset| Duration::try_from_secs_f32(self.f32(offset)).ok();
        Some(Skill {
            id: SkillId(self.u32(skill::ID)),
            profession: Profession::from_id(u32::from(self.u8(skill::PROFESSION))),
            activation: seconds(skill::ACTIVATION)?,
            aftercast: seconds(skill::AFTERCAST)?,
            recharge: Duration::from_secs(u64::from(self.u32(skill::RECHARGE))),
            energy: energy(self.u8(skill::ENERGY_COST)),
            adrenaline: self.u32(skill::ADRENALINE),
            weapon: self.u32(skill::WEAPON_REQ),
            combo: self.u8(skill::COMBO),
            combo_needed: self.u32(skill::COMBO_REQ),
        })
    }
}

/// The game stores the energy cost as a code.
// Utils.au3: UseSkillEx. It reads one hexadecimal digit, and B and C stand for more than they say
fn energy(code: u8) -> u32 {
    match code {
        11 => 15,
        12 => 25,
        other => u32::from(other),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    // Copied from GWA2_Assembly.au3
    const AGENT: &str = "ptr vtable;dword unknown008[4];dword Timer;dword Timer2;\
        ptr NextAgent;dword unknown032[3];long ID;float Z;\
        float Width1;float Height1;float Width2;float Height2;\
        float Width3;float Height3;float Rotation;float RotationCos;\
        float RotationSin;dword NameProperties;dword Ground;dword unknown096;\
        float TerrainNormalX;float TerrainNormalY;dword TerrainNormalZ;byte unknown112[4];\
        float X;float Y;dword Plane;byte unknown128[4];\
        float NameTagX;float NameTagY;float NameTagZ;\
        short VisualEffects;short unknown146;dword unknown148[2];long Type;\
        float MoveX;float MoveY;dword unknown168;float RotationCos2;\
        float RotationSin2;dword unknown180[4];long Owner;\
        dword ItemID;dword ExtraType;dword GadgetID;dword unknown212[3];\
        float AnimationType;dword unknown228[2];float AttackSpeed;float AttackSpeedModifier;\
        short ModelID;short AgentModelType;dword TransmogNpcID;ptr Equipment;\
        dword unknown256;dword unknown260;ptr Tags;short unknown268;\
        byte Primary;byte Secondary;byte Level;byte Team;\
        byte unknown274[2];dword unknown276;\
        float EnergyRegen;float Overcast;float EnergyPercent;dword MaxEnergy;\
        dword unknown296;float HPPips;dword unknown304;float HealthPercent;\
        dword MaxHealth;dword Effects;dword unknown320;\
        byte Hex;byte unknown325[19];dword ModelState;dword TypeMap;\
        dword unknown352[4];dword InSpiritRange;dword VisibleEffects;dword VisibleEffectsID;\
        dword VisibleEffectsHasEnded;dword unknown384;dword LoginNumber;float AnimationSpeed;\
        dword AnimationCode;dword AnimationID;byte unknown404[32];byte LastStrike;\
        byte Allegiance;short WeaponType;short Skill;short unknown442;\
        byte WeaponItemType;byte OffhandItemType;short WeaponItemID;short OffhandItemID;";
    const SKILLBAR_SLOT: &str =
        "long AdrenalineA;long AdrenalineB;dword Recharge;dword SkillID;dword Event;";
    const SKILLBAR_END: &str = "dword disabled;long unknown1[2];dword Casting;long unknown2[2];";
    const SKILL: &str = "long ID;long Unknown1;long campaign;long Type;\
        long Special;long ComboReq;long InflictsCondition;long Condition;\
        long EffectFlag;long WeaponReq;byte Profession;byte Attribute;\
        short Title;long PvPID;\
        byte Combo;byte Target;byte unknown3;byte EquipType;\
        byte Overcast;byte EnergyCost;byte HealthCost;byte unknown4;\
        dword Adrenaline;float Activation;float Aftercast;\
        long Duration0;long Duration15;long Recharge;";

    /// Name, offset and size of each field, placed as C does it.
    fn layout(template: &str) -> Vec<(&str, usize, usize)> {
        let mut end = 0usize;
        let fields = template.split(';').filter(|field| !field.is_empty());
        fields
            .map(|field| {
                let (kind, name) = field.trim().split_once(' ').unwrap();
                let one = match kind {
                    "ptr" | "dword" | "long" | "float" => 4,
                    "short" => 2,
                    "byte" => 1,
                    other => panic!("{other}"),
                };
                let (name, count) = match name.strip_suffix(']') {
                    Some(array) => {
                        let (name, count) = array.split_once('[').unwrap();
                        (name, count.parse().unwrap())
                    }
                    None => (name, 1),
                };
                let offset = end.next_multiple_of(one);
                end = offset + one * count;
                (name, offset, one * count)
            })
            .collect()
    }

    pub fn check(template: &str, expected: &[(&str, usize)]) {
        let layout = layout(template);
        for (name, offset) in expected {
            let field = layout.iter().find(|(field, ..)| field == name).unwrap();
            assert_eq!(field.1, *offset, "{name}");
        }
    }

    pub fn end(template: &str) -> usize {
        let layout = layout(template);
        let (_, offset, size) = layout.last().unwrap();
        offset + size
    }

    #[test]
    fn agent_fields_are_where_the_original_has_them() {
        check(
            AGENT,
            &[
                ("ID", agent::ID),
                ("RotationCos", agent::ROTATION_COS),
                ("RotationSin", agent::ROTATION_SIN),
                ("X", agent::X),
                ("Y", agent::Y),
                ("Plane", agent::PLANE),
                ("Type", agent::TYPE),
                ("MoveX", agent::MOVE_X),
                ("MoveY", agent::MOVE_Y),
                ("Owner", agent::OWNER),
                ("ItemID", agent::ITEM_ID),
                ("GadgetID", agent::GADGET_ID),
                ("AttackSpeed", agent::ATTACK_SPEED),
                ("AttackSpeedModifier", agent::ATTACK_SPEED_MODIFIER),
                ("ModelID", agent::MODEL_ID),
                ("Primary", agent::PRIMARY),
                ("Secondary", agent::SECONDARY),
                ("Level", agent::LEVEL),
                ("EnergyRegen", agent::ENERGY_REGEN),
                ("Overcast", agent::OVERCAST),
                ("EnergyPercent", agent::ENERGY_PERCENT),
                ("MaxEnergy", agent::MAX_ENERGY),
                ("HPPips", agent::HEALTH_PIPS),
                ("HealthPercent", agent::HEALTH_PERCENT),
                ("MaxHealth", agent::MAX_HEALTH),
                ("Effects", agent::EFFECTS),
                ("ModelState", agent::MODEL_STATE),
                ("TypeMap", agent::TYPE_MAP),
                ("LoginNumber", agent::LOGIN_NUMBER),
                ("AnimationID", agent::ANIMATION_ID),
                ("LastStrike", agent::LAST_STRIKE),
                ("Allegiance", agent::ALLEGIANCE),
                ("WeaponType", agent::WEAPON_TYPE),
                ("Skill", agent::SKILL),
                ("WeaponItemID", agent::WEAPON_ITEM_ID),
                ("OffhandItemID", agent::OFFHAND_ITEM_ID),
            ],
        );
        // The names of the unknown fields are their offsets, which checks the way of counting. Only `unknown008` is at 4
        for (name, offset, _) in layout(AGENT) {
            if let Some(named) = name.strip_prefix("unknown") {
                let named = named.parse().unwrap();
                assert_eq!(offset, if named == 8 { 4 } else { named });
            }
        }
        // GWA2.au3 calls it 448, which leaves out OffhandItemID
        assert_eq!(end(AGENT), 450);
        const { assert!(agent::SIZE_LIVING <= 448) };
    }

    #[test]
    fn skillbar_fields_are_where_the_original_has_them() {
        let template = format!("long AgentID;{}{SKILLBAR_END}", SKILLBAR_SLOT.repeat(8));
        check(
            &template,
            &[
                ("AgentID", skillbar::AGENT_ID),
                ("AdrenalineA", skillbar::ADRENALINE),
                ("Recharge", skillbar::RECHARGE),
                ("SkillID", skillbar::SKILL_ID),
                ("disabled", skillbar::DISABLED),
            ],
        );
        assert_eq!(end(SKILLBAR_SLOT), skillbar::SLOT_SIZE);
        assert_eq!(end(&template), skillbar::SIZE);
    }

    #[test]
    fn skill_fields_are_where_the_original_has_them() {
        check(
            SKILL,
            &[
                ("ID", skill::ID),
                ("ComboReq", skill::COMBO_REQ),
                ("WeaponReq", skill::WEAPON_REQ),
                ("Profession", skill::PROFESSION),
                ("Combo", skill::COMBO),
                ("EnergyCost", skill::ENERGY_COST),
                ("Adrenaline", skill::ADRENALINE),
                ("Activation", skill::ACTIVATION),
                ("Aftercast", skill::AFTERCAST),
                ("Recharge", skill::RECHARGE),
            ],
        );
    }
}
