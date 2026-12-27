//! Everything on the map: players, heroes, foes, NPCs, chests, items.

use crate::{AgentId, ItemId, ModelId, Position, Profession, SkillId, math};

/// What an agent is.
// GWA2_ID.au3: region Agents Types
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentKind {
    /// Players, heroes, foes and NPCs.
    Living,
    /// Chests, signposts, gates.
    Static,
    /// An item on the ground.
    Item,
    Other(u32),
}

impl AgentKind {
    pub fn from_id(id: u32) -> Self {
        match id {
            0xDB => Self::Living,
            0x200 => Self::Static,
            0x400 => Self::Item,
            other => Self::Other(other),
        }
    }
}

/// Which side an agent is on.
// GWA2_ID.au3: region Agents Allegiance
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allegiance {
    /// The player and the party. In outposts all players.
    Team,
    /// Animals that can be tamed.
    Animal,
    Foe,
    /// Spirits and pets.
    Spirit,
    Minion,
    /// NPCs, also those that fight along.
    Npc,
    /// Agents that are not living have none.
    Other(u8),
}

impl Allegiance {
    pub fn from_id(id: u8) -> Self {
        match id {
            1 => Self::Team,
            2 => Self::Animal,
            3 => Self::Foe,
            4 => Self::Spirit,
            5 => Self::Minion,
            6 => Self::Npc,
            other => Self::Other(other),
        }
    }
}

/// The dagger attack that last hit an agent: the combo point that the next one needs.
///
/// The game shows it for about 15 seconds, and each player has their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Strike {
    Lead,
    OffHand,
    Dual,
    /// Not one of the numbers that are known.
    Other(u8),
}

impl Strike {
    /// `None` for 0, which is no combo point.
    // GWA2_Assembly.au3: LastStrike of $AGENT_STRUCT_TEMPLATE. The original never uses it. The numbers are to be checked in the game
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => None,
            1 => Some(Self::Lead),
            2 => Some(Self::OffHand),
            3 => Some(Self::Dual),
            other => Some(Self::Other(other)),
        }
    }
}

/// An agent as it was when it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: AgentId,
    pub kind: AgentKind,
    pub allegiance: Allegiance,
    pub model: ModelId,
    pub position: Position,
    /// The level it stands on: see [`crate::Trapezoid::plane`].
    pub plane: u32,
    /// Speed in both directions, 0 when standing.
    pub velocity: (f32, f32),
    /// Cosine and sine of the direction it looks in.
    pub rotation: (f32, f32),
    pub primary: Option<Profession>,
    pub secondary: Option<Profession>,
    pub level: u8,
    /// From 0 to 1.
    pub health: f32,
    /// 0 until its health has changed once in sight of the player.
    pub max_health: u32,
    /// From 0 to 1. Only known for the player and the own heroes.
    pub energy: f32,
    /// 0 unless it is the player or an own hero.
    pub max_energy: u32,
    /// Bits as the game has them: see the constants of [`Agent`].
    pub effects: u32,
    /// Bits as the game has them: see the constants of [`Agent`].
    pub type_map: u32,
    /// What the body is doing, as the game has it.
    pub model_state: u32,
    /// The skill being used.
    pub skill: Option<SkillId>,
    pub animation: u32,
    /// Seconds between two attacks with its weapon, without anything that makes it faster. As the game has it, and probably 0
    /// before its first attack.
    pub attack_time: f32,
    /// What its attack time is multiplied with, below 1 when it attacks faster. As the game has it.
    pub attack_factor: f32,
    /// Health that comes back or is lost, as the game has it.
    pub health_regeneration: f32,
    /// The same for energy.
    pub energy_regeneration: f32,
    /// Part of the energy that is overcast, as the game has it.
    pub overcast: f32,
    /// Only for items on the ground.
    pub item: Option<ItemId>,
    /// Who may pick up an item on the ground. `None`: everyone.
    pub owner: Option<AgentId>,
    /// Kind of a chest or signpost, 0 for others.
    pub gadget: u32,
    /// Number of a player, 0 for all others.
    pub login_number: u32,
    /// Kind of its weapon, as the game has it. 0 while it carries a bundle.
    // CampaignStory.au3: CampaignStoryHasBundle
    pub weapon_type: u32,
    /// The combo point of the player on it.
    pub last_strike: Option<Strike>,
}

impl Agent {
    // Utils-Agents.au3: GetIsBleeding, GetHasCondition, GetHasDeepWound, GetIsPoisoned, GetIsEnchanted, GetHasHex
    pub const EFFECT_BLEEDING: u32 = 0x1;
    pub const EFFECT_CONDITION: u32 = 0x2;
    pub const EFFECT_DEEP_WOUND: u32 = 0x20;
    pub const EFFECT_POISONED: u32 = 0x40;
    pub const EFFECT_ENCHANTED: u32 = 0x80;
    pub const EFFECT_HEX: u32 = 0x800;
    // Utils-Agents.au3: GetIsDead
    pub const EFFECT_DEAD: u32 = 0x10;
    // Utils-Agents.au3: GetIsBoss
    pub const TYPE_BOSS: u32 = 0x400;
    // GWA2_ID.au3: region Agents TypeMap Values. The game gives the last one to idle foes too, not only to spirits of rangers
    pub const TYPE_ATTACK_STANCE: u32 = 0x1;
    pub const TYPE_PARTY: u32 = 0x20000;
    pub const TYPE_IDLE_MINION: u32 = 0x40000;
    // Utils.au3: SPIRIT_TYPES_ARRAY
    pub const TYPES_SPIRIT: [u32; 2] = [0x44000, 0x4C000];
    // Utils-Agents.au3: GetIsKnocked
    pub const STATE_KNOCKED_DOWN: u32 = 0x450;
    // Utils-Agents.au3: GetIsAttacking
    pub const STATES_ATTACKING: [u32; 3] = [0x60, 0x440, 0x460];
    // GWA2.au3: IsCasting
    pub const STATES_CASTING: [u32; 2] = [0x41, 0x245];

    /// An agent with nothing known but these. Tests and `gw-sim` set the rest.
    pub fn new(id: AgentId, kind: AgentKind, allegiance: Allegiance, position: Position) -> Self {
        Self {
            id,
            kind,
            allegiance,
            model: ModelId(0),
            position,
            plane: 0,
            velocity: (0.0, 0.0),
            rotation: (1.0, 0.0),
            primary: None,
            secondary: None,
            level: 0,
            health: 1.0,
            max_health: 0,
            energy: 0.0,
            max_energy: 0,
            effects: 0,
            type_map: 0,
            model_state: 0,
            skill: None,
            animation: 0,
            attack_time: 0.0,
            attack_factor: 0.0,
            health_regeneration: 0.0,
            energy_regeneration: 0.0,
            overcast: 0.0,
            item: None,
            owner: None,
            gadget: 0,
            login_number: 0,
            weapon_type: 0,
            last_strike: None,
        }
    }

    /// The game says it is dead. Foes can also be at 0 health for a moment before that.
    pub fn is_dead(&self) -> bool {
        self.effects & Self::EFFECT_DEAD != 0
    }

    /// Has one of the effects that the constants of [`Agent`] name.
    pub fn has_effect(&self, effect: u32) -> bool {
        self.effects & effect != 0
    }

    /// Way per second.
    pub fn speed(&self) -> f32 {
        math::hypot(self.velocity.0, self.velocity.1)
    }

    pub fn is_moving(&self) -> bool {
        self.velocity != (0.0, 0.0)
    }

    pub fn is_boss(&self) -> bool {
        self.type_map & Self::TYPE_BOSS != 0
    }

    /// It is attacking, or ready to. A foe does so once it has noticed somebody.
    pub fn is_fighting(&self) -> bool {
        self.type_map & Self::TYPE_ATTACK_STANCE != 0
    }

    pub fn is_spirit(&self) -> bool {
        Self::TYPES_SPIRIT.contains(&self.type_map)
    }

    pub fn is_knocked_down(&self) -> bool {
        self.model_state == Self::STATE_KNOCKED_DOWN
    }

    /// It strikes or shoots with its weapon, so its target is in reach. Not while it walks up to it.
    pub fn is_attacking(&self) -> bool {
        Self::STATES_ATTACKING.contains(&self.model_state)
    }

    pub fn is_casting(&self) -> bool {
        self.skill.is_some() || Self::STATES_CASTING.contains(&self.model_state)
    }

    /// The player or one of the own heroes, not those of other players.
    // Utils-Agents.au3: IsMine
    pub fn is_mine(&self) -> bool {
        self.max_energy > 0
    }

    /// A living foe worth fighting.
    ///
    /// The original leaves out [`Self::TYPE_IDLE_MINION`], to leave alone the spirits of rangers. Whole groups of idle foes have
    /// this type too, such as the mantids of Wajjun Bazaar, so it counts here.
    // Utils-Agents.au3: EnemyAgentFilter
    pub fn is_enemy(&self) -> bool {
        self.allegiance == Allegiance::Foe && !self.has_no_health() && !self.is_dead()
    }

    /// A living NPC one could talk to.
    // Utils-Agents.au3: NPCAgentFilter
    pub fn is_npc(&self) -> bool {
        self.allegiance == Allegiance::Npc && !self.has_no_health() && !self.is_dead()
    }

    /// Health is 0, whether or not the game calls it dead yet.
    // Utils.au3: IsNearlyEqual
    pub fn has_no_health(&self) -> bool {
        self.health.abs() < 0.0001
    }

    /// Points of energy, for the player and the own heroes.
    // Utils-Agents.au3: GetEnergy
    pub fn energy_points(&self) -> f32 {
        self.energy * self.max_energy as f32
    }

    pub fn distance_to(&self, other: &Agent) -> f32 {
        self.position.distance_to(other.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foe() -> Agent {
        let mut foe = Agent::new(
            AgentId(5),
            AgentKind::Living,
            Allegiance::Foe,
            Position::default(),
        );
        foe.type_map = 0x1;
        foe
    }

    #[test]
    fn only_living_foes_are_enemies() {
        assert!(foe().is_enemy());

        let mut dead = foe();
        dead.effects = 0x10 | 0x2;
        assert!(!dead.is_enemy());

        let mut dying = foe();
        dying.health = 0.0;
        assert!(!dying.is_enemy());

        // As read in the game from the mantids of Wajjun Bazaar
        let mut idle = foe();
        idle.type_map = 0x40000;
        assert!(idle.is_enemy());

        let mut npc = foe();
        npc.allegiance = Allegiance::Npc;
        assert!(!npc.is_enemy());
        assert!(npc.is_npc());
    }
}
