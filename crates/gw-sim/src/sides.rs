//! Who fights whom. The party and what it makes are one side, and all foes are another. But foes can also be of a camp that fights
//! other foes.
//! And minions that have lost their master fight everybody.

use std::time::Duration;

use crate::unit::{Role, Unit};

/// The camp somebody belongs to, and the camps it fights.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Side {
    camp: u32,
    against: u32,
    /// Those without a master are a side for themselves, with those that lost theirs at the same moment.
    free_since: Option<Duration>,
}

impl Side {
    pub const PARTY: Self = Self {
        camp: 1,
        against: !1,
        free_since: None,
    };
    /// Fights nobody but the party.
    pub const FOES: Self = Self {
        camp: 1 << 1,
        against: Self::PARTY.camp,
        free_since: None,
    };

    /// Fights everybody since then.
    // https://wiki.guildwars.com/wiki/Minion
    pub fn free(since: Duration) -> Self {
        Self {
            camp: 1 << 31,
            against: !0,
            free_since: Some(since),
        }
    }

    pub fn is_free(self) -> bool {
        self.free_since.is_some()
    }

    /// Numbers above 30 cannot be told apart from 30.
    pub fn of_camp(camp: u32, fights: impl IntoIterator<Item = u32>) -> Self {
        let bit = |camp: u32| 1 << camp.clamp(1, 30);
        let others = fights.into_iter().map(bit);
        Self {
            camp: bit(camp),
            against: others.fold(Self::PARTY.camp, |all, other| all | other),
            free_since: None,
        }
    }

    /// The camp of somebody and those it fights, as bits. Those without a master fight everybody else.
    pub fn camps(self) -> (u32, u32) {
        match self.is_free() {
            true => (!0, !0),
            false => (self.camp, self.against),
        }
    }

    pub fn is_against(self, other: Self) -> bool {
        if self.is_free() || other.is_free() {
            return self.free_since != other.free_since;
        }
        self.against & other.camp != 0 || other.against & self.camp != 0
    }

    pub fn is_hostile(self) -> bool {
        self.camp != Self::PARTY.camp
    }

    /// The camps of these foes that it fights at the moment, with one more.
    pub fn and(self, at_war: u32) -> u32 {
        at_war | self.camp
    }
}

impl Unit {
    /// Fights on the side of the foes.
    pub fn is_hostile(&self) -> bool {
        self.side.is_hostile()
    }

    /// Whether the two would fight each other.
    pub fn is_against(&self, other: &Self) -> bool {
        self.side.is_against(other.side)
    }

    /// Whether it has noticed the camp of the other one. Everybody but foes always has.
    pub fn has_noticed(&self, other: &Self) -> bool {
        !self.is_foe() || other.side.and(self.at_war) == self.at_war
    }

    /// It would attack the other one now.
    pub fn fights(&self, other: &Self) -> bool {
        self.is_against(other) && self.has_noticed(other) && !other.is_unseen()
    }

    /// Begins to fight a camp. Returns whether that is new.
    pub fn notice(&mut self, side: Side) -> bool {
        let before = self.at_war;
        let at_war = side.and(before);
        let is_new = self.is_foe() && at_war != before && !self.heeds_nobody();
        if is_new {
            self.at_war = at_war;
        }
        is_new
    }

    /// Notices a camp, and stops what it did in peace.
    pub fn begins_to_fight(&mut self, side: Side) {
        if self.notice(side)
            && let Role::Foe { awake, .. } = &mut self.role
            && !std::mem::replace(awake, true)
        {
            self.agent.animation += 1;
        }
    }

    /// Whether [`Self::fights_only`] changes nothing.
    pub fn fights_already(&self, camps: u32) -> bool {
        let is_awake = matches!(self.role, Role::Foe { awake: true, .. });
        self.at_war == camps && self.told.is_empty() && (!self.is_foe() || is_awake == (camps != 0))
    }

    /// Stops fighting all but these camps, and goes back to what it did before if none is left.
    pub fn fights_only(&mut self, camps: u32) {
        self.at_war = camps;
        self.told.clear();
        if let Role::Foe { awake, .. } = &mut self.role {
            *awake = camps != 0;
        }
    }

    /// A foe that does not begin fights.
    pub fn is_passive(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.is_passive || kind.heeds_nobody)
    }

    /// A foe whom other groups do not bring into their fights.
    pub fn hears_nobody(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.hears_nobody)
    }

    /// A foe that does not bring other groups into its fights.
    pub fn calls_nobody(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.calls_nobody)
    }

    /// A foe that has died before and came again: the party gets nothing for it.
    pub fn has_returned(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.has_returned)
    }

    fn heeds_nobody(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.heeds_nobody)
    }

    /// The number of the group that a foe belongs to.
    pub fn group(&self) -> Option<u32> {
        match &self.role {
            Role::Foe { kind, .. } => kind.group,
            _ => None,
        }
    }

    /// The party of a foe is only its own group. In recordings Healing Burst and Heaven's Delight healed nearly all of that in reach,
    /// and none of about 270 others who stood there too. The wiki does not say what a party of foes is.
    pub fn is_in_party_of(&self, other: &Self) -> bool {
        !(self.is_foe() && other.is_foe()) || self.group() == other.group()
    }

    /// "Resurrect target party member": https://wiki.guildwars.com/wiki/Flesh_of_My_Flesh. Peasants and guards are in no party.
    /// Other allies are in one if they came with the same team of a mission, such as the henchmen of another party.
    pub fn may_revive(&self, other: &Self) -> bool {
        let is_in_ours = |unit: &Self| unit.is_party() || unit.is_companion();
        match (is_in_ours(self), is_in_ours(other)) {
            (true, true) => true,
            (false, false) if self.is_foe() || other.is_foe() => true,
            (false, false) => self.names[1].is_some() && self.names[1] == other.names[1],
            _ => false,
        }
    }

    /// A foe that has noticed the party.
    pub fn fights_party(&self) -> bool {
        self.is_awake_foe() && self.at_war & Side::PARTY.camp != 0
    }

    /// What the party has made or a member of it, or a foe: whom others notice. Nobody notices spirits.
    pub fn is_noticed(&self) -> bool {
        self.is_up() && !self.is_unseen() && (self.is_somebody() || self.minion.is_some())
    }
}
