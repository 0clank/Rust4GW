//! Who fights whom. The party and what it makes are one side, and all foes are another. But foes can also be of a camp that fights
//! other foes.

use crate::unit::{Role, Unit};

/// The camp somebody belongs to, and the camps it fights.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Side {
    camp: u32,
    against: u32,
}

impl Side {
    pub const PARTY: Self = Self {
        camp: 1,
        against: !1,
    };
    /// Fights nobody but the party.
    pub const FOES: Self = Self {
        camp: 1 << 1,
        against: Self::PARTY.camp,
    };

    /// Numbers above 31 cannot be told apart from 31.
    pub fn of_camp(camp: u32, fights: impl IntoIterator<Item = u32>) -> Self {
        let bit = |camp: u32| 1 << camp.clamp(1, 31);
        let others = fights.into_iter().map(bit);
        Self {
            camp: bit(camp),
            against: others.fold(Self::PARTY.camp, |all, other| all | other),
        }
    }

    pub fn is_against(self, other: Self) -> bool {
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
        self.is_against(other) && self.has_noticed(other)
    }

    /// Begins to fight a camp. Returns whether that is new.
    pub fn notice(&mut self, side: Side) -> bool {
        let before = self.at_war;
        let at_war = side.and(before);
        let is_new = self.is_foe() && at_war != before;
        if is_new {
            self.at_war = at_war;
        }
        is_new
    }

    /// Stops fighting all but these camps, and goes back to what it did before if none is left.
    pub fn fights_only(&mut self, camps: u32) {
        self.at_war = camps;
        if let Role::Foe { awake, .. } = &mut self.role {
            *awake = camps != 0;
        }
    }

    /// A foe that does not begin fights.
    pub fn is_passive(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.is_passive)
    }

    /// A foe that has noticed the party.
    pub fn fights_party(&self) -> bool {
        self.is_awake_foe() && self.at_war & Side::PARTY.camp != 0
    }

    /// What the party has made or a member of it, or a foe: whom others notice. Nobody notices spirits.
    pub fn is_noticed(&self) -> bool {
        self.is_up() && (self.is_party() || self.is_foe() || self.minion.is_some())
    }
}
