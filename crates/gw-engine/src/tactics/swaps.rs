//! Which weapon set the player has in its hands, and when it takes another one.
//!
//! The uses are those of <https://wiki.guildwars.com/wiki/Weapon_swap> and of the builds on PvX. It only works where the game tells which
//! set is in the hands, and that is not read from the real one yet.

use std::collections::HashSet;
use std::time::Duration;

use gw_core::{Agent, Command, SkillId, WeaponSet, range};
use serde::Deserialize;

use super::decide::{CRIPPLED, Choice, Place, Scene, decide_among};
use super::rules::Kind;
use crate::combat::Fighter;
use crate::watch;

/// In danger with less than the first part of the health, until it is above the second again.
// Not from a source: the wiki only says that a shield is for when the player is attacked
const DANGER: (f32, f32) = (0.5, 0.75);
/// More than any skill costs.
const ENOUGH: f32 = 1_000.0;
const LOOK_PAUSE: Duration = Duration::from_millis(50);
/// On top of twice the delay to the server.
const LATE: Duration = Duration::from_millis(1_000);
/// A set that did not come is not tried again for this time.
const REST: Duration = Duration::from_secs(5);

/// What a weapon set is for. A skill that is named comes before enchantments, and those before other spells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    /// Such as one that halves the times of spells.
    Spells,
    /// For one that makes them last longer.
    Enchantments,
    /// While the skill that is wanted costs more than there is. A set that gives no more energy at once stays in the hands until its
    /// attacks have brought enough.
    LowEnergy,
    /// While the player has little health and uses nothing that is for another set.
    Danger,
    /// While the foe is out of reach for a melee attack, and the player is crippled or the foe moves.
    OutOfReach,
}

/// A weapon set besides the first one, and when the player takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub set: WeaponSet,
    pub uses: HashSet<Use>,
    pub skills: HashSet<SkillId>,
}

/// What is remembered of the sets.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Hands {
    /// The maximum energy with each set, as it was seen.
    energy: [Option<u32>; 4],
    in_danger: bool,
    /// Nothing is tried until then, because the game did not do it.
    rests_until: Duration,
}

impl Hands {
    fn energy_with(&self, set: WeaponSet) -> Option<u32> {
        self.energy[usize::from(set.number()) - 1]
    }

    fn sees(&mut self, worn: WeaponSet, me: &Agent) {
        self.energy[usize::from(worn.number()) - 1] = Some(me.max_energy);
        let (below, above) = DANGER;
        self.in_danger = me.health < if self.in_danger { above } else { below };
    }

    /// The set for this moment.
    fn wanted(&self, swaps: &[Swap], places: &[Place], scene: &Scene) -> WeaponSet {
        let set_for = |wanted: Use| {
            let mut swaps = swaps.iter().filter(|swap| swap.uses.contains(&wanted));
            swaps.next().map(|swap| swap.set)
        };
        let has = scene.me.energy_points();
        let now = scene.me.max_energy as f32;
        // The energy changes with the set by as much as the maximum does
        let with = |set: WeaponSet| Some(has + self.energy_with(set)? as f32 - now);
        let choose = |energy: f32, has_weapon: bool| {
            let me = with_energy(scene.me, energy);
            let is_usable = |place: &Place| has_weapon || !place.rule.kind.is_attack();
            decide_among(places, &scene.seen_by(&me), is_usable).choice
        };
        let is_fighting = scene.foe.id != scene.me.id;
        let usual = with(WeaponSet::FIRST).unwrap_or(has);
        let choice = choose(usual, true);

        if let Some(rich) = set_for(Use::LowEnergy) {
            // It has to be tried once to know how much it gives, and one that gives nothing by itself brings it with attacks.
            // One that gives more is a staff or the like, and attack skills need the first one
            let (energy, is_of_use, has_weapon) = match with(rich) {
                Some(energy) if energy > usual => (energy, true, false),
                Some(_) => (ENOUGH, is_fighting, true),
                None => (ENOUGH, true, true),
            };
            let priority = |choice: &Option<Choice>| choice.as_ref().map(|it| it.priority);
            if is_of_use && priority(&choose(energy, has_weapon)) > priority(&choice) {
                return rich;
            }
        }

        let is_away = is_fighting && is_away(scene.me, scene.foe, &scene.effects);
        let idle = [(Use::Danger, self.in_danger), (Use::OutOfReach, is_away)];
        let mut idle = idle.into_iter().filter(|(_, is_so)| *is_so);
        let idle = idle.find_map(|(wanted, _)| set_for(wanted));
        let idle = idle.unwrap_or(WeaponSet::FIRST);
        let Some(place) = choice.map(|it| &places[it.index]) else {
            return idle;
        };
        let kind = place.rule.kind;
        let named = swaps
            .iter()
            .find(|swap| swap.skills.contains(&place.skill.id));
        let for_skill = named
            .map(|swap| swap.set)
            .or_else(|| set_for(Use::Enchantments).filter(|_| kind == Kind::Enchantment))
            .or_else(|| set_for(Use::Spells).filter(|_| kind.is_spell()));
        let costs = place.skill.energy as f32;
        let can_pay = |set: &WeaponSet| with(*set).is_none_or(|energy| energy >= costs);
        match for_skill.filter(can_pay) {
            Some(set) => set,
            None if kind.is_attack() || !can_pay(&idle) => WeaponSet::FIRST,
            None => idle,
        }
    }
}

/// The foe is out of reach for a melee attack, and hard to catch.
pub(super) fn is_away(me: &Agent, foe: &Agent, effects: &[(SkillId, Option<Duration>)]) -> bool {
    let is_crippled = effects.iter().any(|(effect, _)| *effect == CRIPPLED);
    foe.distance_to(me) > range::exact::NEARBY && (is_crippled || foe.is_moving())
}

/// An attack that is not used until the foe is in reach again, because the player has something else in its hands until then.
pub(super) fn waits_for_foe(swaps: &[Swap], skill: SkillId, kind: Kind) -> bool {
    let is_named = swaps.iter().any(|swap| swap.skills.contains(&skill));
    let mut uses = swaps.iter().flat_map(|swap| &swap.uses);
    kind.is_attack() && !is_named && uses.any(|it| *it == Use::OutOfReach)
}

/// The player as it would be with so much energy.
fn with_energy(me: &Agent, points: f32) -> Agent {
    let most = points.max(1.0).ceil();
    Agent {
        max_energy: most as u32,
        energy: points.max(0.0) / most,
        ..me.clone()
    }
}

impl Fighter<'_> {
    /// The set that the next skill or the moment needs. `None` if the player has it in its hands already.
    pub(super) fn wanted_set(
        &self,
        hands: &mut Hands,
        places: &[Place],
        scene: &Scene,
    ) -> watch::Result<Option<WeaponSet>> {
        let swaps = scene.book.swaps();
        if swaps.is_empty() || scene.now < hands.rests_until {
            return Ok(None);
        }
        // Whoever holds ashes or something else would lose it
        let is_holding = scene.me.weapon_type == 0;
        let Some(worn) = self.worn_set()?.filter(|_| !is_holding) else {
            return Ok(None);
        };
        hands.sees(worn, scene.me);
        let wanted = hands.wanted(swaps, places, scene);
        Ok((wanted != worn).then_some(wanted))
    }

    /// Has the first set in its hands again.
    pub(crate) fn takes_first_set(&mut self) -> watch::Result<()> {
        let rules = self.options.rules.as_ref();
        if rules.is_none_or(|book| book.swaps().is_empty()) {
            return Ok(());
        }
        match self.worn_set()? {
            None | Some(WeaponSet::FIRST) => Ok(()),
            Some(_) => self.takes(WeaponSet::FIRST),
        }
    }

    fn worn_set(&self) -> watch::Result<Option<WeaponSet>> {
        let watch = self.watch;
        watch.read(|| watch.session.weapon_set())
    }

    pub(super) fn takes(&mut self, wanted: WeaponSet) -> watch::Result<()> {
        let watch = self.watch;
        let session = watch.session;
        let limit = 2 * session.ping().unwrap_or_default() + LATE;
        watch.send(Command::ChangeWeaponSet(wanted))?;
        let start = session.now();
        loop {
            session.sleep(LOOK_PAUSE)?;
            if self.worn_set()? == Some(wanted) {
                session.debug(format!("Weapon set {}", wanted.number()));
                return Ok(());
            }
            if watch.me()?.is_dead() || self.is_to_cut_short() {
                return Ok(());
            }
            if session.now().saturating_sub(start) > limit {
                self.memory.hands.rests_until = session.now() + REST;
                session.debug(format!("Weapon set {} did not come", wanted.number()));
                return Ok(());
            }
        }
    }
}
