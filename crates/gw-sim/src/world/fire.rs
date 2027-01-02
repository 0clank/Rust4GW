//! What is carried in both hands and burns: torches for braziers, and the Asura Flame Staff for spider webs and eggs. And the
//! Everlasting Mobstopper, which captures skeletons.

use std::time::Duration;

use gw_core::{ActiveEffect, AgentId, SkillId, range};

use super::{Happened, World};
use crate::stuff::{Stuff, Tool};
use crate::unit::Role;

/// How long a torch burns: https://wiki.guildwars.com/wiki/Lit_Torch
const TORCH_BURNS: Duration = Duration::from_secs(30);
const LIT_TORCH: SkillId = SkillId(2545);
/// https://wiki.guildwars.com/wiki/Asuran_Flame_Staff
const FLAME_STAFF: SkillId = SkillId(2429);
/// Until the next one can be captured: https://wiki.guildwars.com/wiki/Weakened_by_Dhuum
const WEAKENED: (SkillId, Duration) = (SkillId(3077), Duration::from_secs(60));
/// What can be captured. https://wiki.guildwars.com/wiki/Everlasting_Mobstopper: "any nearly dead skeleton or skeleton corpse in
/// your area"
const CAPTURED: &str = "Skeleton";
/// Part of its health that somebody has who is nearly dead. A guess, because the wiki has no number.
const NEARLY_DEAD: f32 = 0.25;

impl World {
    /// The player takes this in both hands.
    pub(super) fn take_in_hands(&mut self, mut bundle: Stuff) {
        let began = self.now - self.arrived_at;
        let holds_staff = bundle.tool == Some(Tool::FlameStaff);
        let player = &mut self.units[0];
        player.agent.weapon_type = 0;
        player.effects.retain(|it| it.skill != FLAME_STAFF);
        if holds_staff {
            player.effects.push(ActiveEffect {
                skill: FLAME_STAFF,
                duration: None,
                began,
            });
        }
        if let Some(name) = &bundle.name {
            self.goals.takes(name.clone());
        }
        bundle.strikes_party = false;
        player.bundle = Some(bundle);
        self.show_carried();
    }

    /// The player has given away what it carried.
    pub(super) fn empty_hands(&mut self) {
        if let Some(player) = self.units.first_mut()
            && player.bundle.take().is_some()
        {
            player.agent.weapon_type = 1;
            player.effects.retain(|it| it.skill != FLAME_STAFF);
            self.show_carried();
        }
    }

    /// Somebody has nothing in its hands any more, and it lies there. Returns whether it had anything. A torch burns on for a while: "The
    /// effect persists on your character when the torch is dropped."
    pub(super) fn lay_down(&mut self, index: usize) -> bool {
        let unit = &mut self.units[index];
        let (at, plane) = (unit.agent.position, unit.agent.plane);
        let Some(mut bundle) = unit.bundle.take() else {
            return false;
        };
        unit.agent.weapon_type = 1;
        unit.effects.retain(|it| it.skill != FLAME_STAFF);
        let charge = std::mem::take(&mut bundle.charge);
        self.show_carried();
        match bundle.tool {
            Some(Tool::Urn) => self.shield_from_urn(index, charge),
            Some(Tool::Spear) => self.strike_with_spear(index, at, charge),
            _ => {}
        }
        self.drop_on(at, plane, bundle);
        true
    }

    pub(super) fn has_in_hands(&self, tool: Tool) -> bool {
        let player = self.units.first();
        let bundle = player.and_then(|it| it.bundle.as_ref());
        bundle.is_some_and(|it| it.tool == Some(tool))
    }

    fn has_effect(&self, skill: SkillId) -> bool {
        let player = self.units.first();
        player.is_some_and(|it| it.effects.iter().any(|it| it.skill == skill))
    }

    /// A burning torch in the hands of the player.
    pub fn has_lit_torch(&self) -> bool {
        self.has_in_hands(Tool::Torch) && self.has_effect(LIT_TORCH)
    }

    /// A brazier that burns lights a torch, and one that does not is lit by it. The last of a group opens the way.
    // https://wiki.guildwars.com/wiki/Flame_Brazier
    pub(super) fn touch_brazier(&mut self, index: usize) {
        let Role::Brazier { burns, group } = self.units[index].role else {
            return;
        };
        if burns {
            if self.has_in_hands(Tool::Torch) {
                self.affect(0, LIT_TORCH, TORCH_BURNS);
            }
            return;
        }
        if !self.has_lit_torch() {
            return;
        }
        let id = self.units[index].id();
        if let Role::Brazier { burns, .. } = &mut self.units[index].role {
            *burns = true;
        }
        self.happened(Happened::BrazierLit(id));
        let is_dark =
            |role: &Role| matches!(role, Role::Brazier { burns: false, group: it } if *it == group);
        if self.units.iter().any(|it| is_dark(&it.role)) {
            return;
        }
        let groups = self.here().map(|map| &map.when_lit);
        let changes = group.and_then(|it| groups?.get(it)).cloned();
        if let Some(changes) = changes {
            changes(self);
        }
    }

    /// A web or an egg, which only the flame staff burns.
    // https://wiki.guildwars.com/wiki/Asura_Flame_Staff
    pub(super) fn burn(&mut self, index: usize) {
        if !self.has_in_hands(Tool::FlameStaff) {
            return;
        }
        let Role::Web(changes) = &self.units[index].role else {
            return;
        };
        let changes = changes.clone();
        let burnt = self.units.remove(index);
        self.happened(Happened::Burnt(burnt.id()));
        changes(self);
    }

    /// Whom the player would capture now: the nearest one, dead or nearly so.
    pub(super) fn may_capture(&self) -> Result<AgentId, &'static str> {
        let own = self.units.first().ok_or("there is no player")?;
        if self.has_effect(WEAKENED.0) {
            return Err("the player is Weakened by Dhuum");
        }
        let creatures = [CAPTURED.to_owned()];
        let all = self.units.iter().enumerate();
        let near = all.filter(|(index, it)| {
            it.is_foe()
                && it.distance_to(own) <= range::exact::AREA
                && (it.agent.is_dead() || it.health_part() < NEARLY_DEAD)
                && self.is_creature(*index, &creatures)
        });
        let nearest =
            near.min_by(|(_, a), (_, b)| a.distance_to(own).total_cmp(&b.distance_to(own)));
        nearest
            .map(|(_, it)| it.id())
            .ok_or("there is no nearly dead skeleton near the player")
    }

    /// It leaves nothing behind, and the player cannot do this again for a while.
    pub(super) fn capture(&mut self, id: AgentId, captured: Stuff) {
        self.units.retain(|it| it.id() != id);
        self.affect(0, WEAKENED.0, WEAKENED.1);
        self.happened(Happened::Captured(id));
        if !self.put_away(captured.clone(), false) {
            self.drop_stuff(self.units[0].agent.position, captured, None);
        }
    }
}
