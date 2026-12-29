//! Everything that happened in a simulated run, for the page of the build editor that shows it in detail: who hurt and healed whom, each
//! use of a skill, how long it was recharging afterwards, and what was on whom. The sums are in `statistics.rs`, for a short look.
//!
//! Each list has its own kind of row, with the time in front, in milliseconds since the start.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::{AgentId, SkillId};
use gw_sim::fight::Condition;
use gw_sim::{ByArrows, Entry, GroundEffect, Happened, HasOn, Sim, World};
use serde::Serialize;

use super::journey;

/// Between two looks at what somebody has on, and at skills that recharge.
const EVERY: Duration = Duration::from_millis(100);
/// So many looks between two at what arrows did.
const APART: u32 = 10;
const NONE: SkillId = SkillId(0);

fn millis(time: Duration) -> u64 {
    time.as_millis() as u64
}

/// To a tenth of a point.
fn round(points: f32) -> f64 {
    (f64::from(points) * 10.0).round() / 10.0
}

/// Something that goes on for a while: from when, until when, and what.
type Spans<K> = Vec<(u64, u64, K)>;

/// What goes on at the moment, and since when.
struct Going<K>(BTreeMap<K, u64>);

impl<K: Ord + Copy> Going<K> {
    /// Whatever is not in `now` any more is over.
    fn look(&mut self, now: impl IntoIterator<Item = K>, at: u64, over: &mut Spans<K>) {
        let mut before = std::mem::take(&mut self.0);
        for it in now {
            let since = before.remove(&it).unwrap_or(at);
            self.0.insert(it, since);
        }
        over.extend(before.into_iter().map(|(it, since)| (since, at, it)));
    }
}

/// A member of the party and one of its skills.
type Own = (AgentId, SkillId);

#[derive(Default)]
struct Spent {
    on: Spans<HasOn>,
    awake: Spans<AgentId>,
    unpaid: Spans<Own>,
    /// With when the skill was to be ready again.
    recharging: Vec<(u64, u64, Own)>,
}

/// What arrows did until now, to tell what is new.
#[derive(Default)]
struct Arrows {
    before: BTreeMap<(AgentId, AgentId, SkillId), f32>,
    rows: Vec<Arrow>,
}

/// When, to whom, by whom, with which skill, and how many points.
type Arrow = (u64, u32, u32, u32, f64);

impl Arrows {
    fn look(&mut self, all: impl Iterator<Item = ByArrows>, at: u64) {
        // Somebody can change sides
        let mut sums = BTreeMap::<_, f32>::new();
        for it in all {
            *sums.entry((it.target, it.by, it.skill)).or_default() += it.points;
        }
        for ((target, by, skill), points) in &sums {
            let before = self.before.get(&(*target, *by, *skill));
            let new = round(points - before.copied().unwrap_or(0.0));
            if new > 0.0 {
                self.rows.push((at, target.0, by.0, skill.0, new));
            }
        }
        self.before = sums;
    }
}

pub struct Watched {
    looks: u32,
    members: u32,
    on: Going<HasOn>,
    awake: Going<AgentId>,
    unpaid: Going<Own>,
    /// Since when, and until when.
    recharging: BTreeMap<Own, (u64, u64)>,
    spent: Spent,
    lost: Arrows,
    healed: Arrows,
    energised: Arrows,
}

pub type Shared = Arc<Mutex<Watched>>;

pub fn watch(sim: &Sim, members: u32, journey: journey::Shared) -> Shared {
    let watched = Shared::new(Mutex::new(Watched {
        looks: 0,
        members,
        on: Going(BTreeMap::new()),
        awake: Going(BTreeMap::new()),
        unpaid: Going(BTreeMap::new()),
        recharging: BTreeMap::new(),
        spent: Spent::default(),
        lost: Arrows::default(),
        healed: Arrows::default(),
        energised: Arrows::default(),
    }));
    let own = watched.clone();
    sim.world(|world| look(world, own, journey));
    watched
}

fn look(world: &mut World, watched: Shared, journey: journey::Shared) {
    if let (Ok(mut watched), Ok(journey)) = (watched.lock(), journey.lock()) {
        if journey.is_over(world) {
            return watched.end(world);
        }
        watched.look(world);
    }
    world.after(EVERY, |world| look(world, watched, journey));
}

impl Watched {
    fn look(&mut self, world: &World) {
        let at = millis(world.now());
        let spent = &mut self.spent;
        self.on.look(world.all_on(), at, &mut spent.on);
        self.awake.look(world.awake_foes(), at, &mut spent.awake);
        let mut unpaid = Vec::new();
        let mut recharging = BTreeMap::new();
        for member in (1..=self.members).map(AgentId) {
            for slot in world.bar_of(member) {
                let own = (member, slot.skill);
                let ready_at = millis(slot.ready_at);
                if ready_at > at {
                    // Used again, or something made it shorter or longer
                    let since = self.recharging.get(&own).map(|it| it.0);
                    recharging.insert(own, (since.unwrap_or(at), ready_at));
                } else if !slot.is_paid {
                    unpaid.push(own);
                }
            }
        }
        self.unpaid.look(unpaid, at, &mut spent.unpaid);
        let before = std::mem::replace(&mut self.recharging, recharging);
        let over = before.into_iter();
        let over = over.filter(|(own, _)| !self.recharging.contains_key(own));
        spent
            .recharging
            .extend(over.map(|(own, (since, until))| (since, until.min(at), own)));
        if self.looks.is_multiple_of(APART) {
            self.lost.look(world.lost_to_arrows(), at);
            self.healed.look(world.healed_by_arrows(), at);
            self.energised.look(world.energised_by_arrows(), at);
        }
        self.looks += 1;
    }

    /// When the run is over, so is everything that was still going on.
    fn end(&mut self, world: &World) {
        let at = millis(world.now());
        let spent = &mut self.spent;
        self.on.look([], at, &mut spent.on);
        self.awake.look([], at, &mut spent.awake);
        self.unpaid.look([], at, &mut spent.unpaid);
        let over = std::mem::take(&mut self.recharging).into_iter();
        spent
            .recharging
            .extend(over.map(|(own, (since, until))| (since, until.min(at), own)));
        self.lost.look(world.lost_to_arrows(), at);
        self.healed.look(world.healed_by_arrows(), at);
        self.energised.look(world.energised_by_arrows(), at);
    }
}

/// How the use of a skill ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum End {
    Done,
    Failed,
    Interrupted,
    KnockedDown,
    Died,
    GivenUp,
}

/// From, to, by whom, on whom, which skill, for how much energy, and how it ended.
type Use = (u64, u64, u32, u32, u32, u32, End);

/// From, to, on whom, by whom, with which skill, and which condition it is.
type On = (u64, u64, u32, u32, u32, Option<&'static str>);

#[derive(Default, Serialize)]
pub struct Details {
    /// By whom, to whom, with which skill, how many points, how many more it would have been, and whether it was critical.
    hurt: Vec<(u64, u32, u32, u32, f64, f64, u8)>,
    /// By whom, to whom, with which skill, how many points, and how many of them were useful.
    healed: Vec<(u64, u32, u32, u32, f64, f64)>,
    /// Who got energy at once, by which skill, and how much.
    energised: Vec<(u64, u32, u32, u32)>,
    used: Vec<Use>,
    /// With the weapon only: by whom and on whom.
    attacks: Vec<(u64, u32, u32)>,
    /// Shots that came down without doing anything: by whom and on whom.
    lost_shots: Vec<(u64, u32, u32)>,
    /// By whom, who, which skill, and with which skill.
    interrupted: Vec<(u64, u32, u32, u32, u32)>,
    /// By whom, who, and how long.
    knocked_down: Vec<(u64, u32, u32, u64)>,
    died: Vec<(u64, u32)>,
    revived: Vec<(u64, u32)>,
    sets: Vec<(u64, u8)>,
    /// What arrows took and gave in each second: to whom, by whom, with which skill, and how much.
    lost_to_arrows: Vec<Arrow>,
    healed_by_arrows: Vec<Arrow>,
    energised_by_arrows: Vec<Arrow>,
    on: Vec<On>,
    /// From, to and who: foes that had noticed somebody.
    awake: Vec<(u64, u64, u32)>,
    /// From, to, which member and which skill.
    recharging: Vec<(u64, u64, u32, u32)>,
    /// The same, when a skill was ready but could not be paid.
    unpaid: Vec<(u64, u64, u32, u32)>,
    /// What the ground of the map does to those who are on it. In the lists above, they have it from themselves.
    of_ground: Vec<u32>,
}

fn name(condition: Condition) -> &'static str {
    match condition {
        Condition::Bleeding => "Bleeding",
        Condition::Blind => "Blind",
        Condition::Burning => "Burning",
        Condition::CrackedArmor => "Cracked Armor",
        Condition::Crippled => "Crippled",
        Condition::Dazed => "Dazed",
        Condition::DeepWound => "Deep Wound",
        Condition::Poison => "Poison",
        Condition::Weakness => "Weakness",
        Condition::Disease => "Disease",
    }
}

/// Everything about a run that is over.
pub fn read<'a>(
    sim: &Sim,
    watched: &Shared,
    ground: impl Iterator<Item = &'a GroundEffect>,
) -> Result<Details, String> {
    let mut watched = watched.lock().map_err(|error| error.to_string())?;
    sim.world(|world| watched.end(world));
    let mut details = Details::of_log(&sim.log());
    details.lost_to_arrows = std::mem::take(&mut watched.lost.rows);
    details.healed_by_arrows = std::mem::take(&mut watched.healed.rows);
    details.energised_by_arrows = std::mem::take(&mut watched.energised.rows);
    let spent = std::mem::take(&mut watched.spent);
    let on = spent.on.into_iter().map(|(from, to, it)| {
        let condition = it.condition.map(name);
        (from, to, it.on.0, it.by.0, it.skill.0, condition)
    });
    details.on = on.collect();
    let awake = spent.awake.into_iter();
    details.awake = awake.map(|(from, to, id)| (from, to, id.0)).collect();
    let of_member =
        |(from, to, (member, skill)): (u64, u64, Own)| (from, to, member.0 - 1, skill.0);
    details.recharging = spent.recharging.into_iter().map(of_member).collect();
    details.recharges_begin_with_uses();
    details.unpaid = spent.unpaid.into_iter().map(of_member).collect();
    details.of_ground = ground.map(|it| it.skill().0).collect();
    Ok(details)
}

impl Details {
    fn of_log(log: &[Entry]) -> Self {
        let mut all = Self::default();
        // Shouts and stances can come in the middle of another skill
        let mut open: BTreeMap<(AgentId, SkillId), Use> = BTreeMap::new();
        for entry in log {
            let t = millis(entry.at);
            match &entry.what {
                Happened::Hurt {
                    target,
                    by,
                    points,
                    dealt,
                    critical,
                    skill,
                    ..
                } => {
                    let more = round(dealt - points);
                    let (by, target) = (by.0, target.0);
                    let is_critical = u8::from(*critical);
                    let row = (t, by, target, skill.0, round(*points), more, is_critical);
                    all.hurt.push(row);
                }
                Happened::Healed {
                    target,
                    by,
                    skill,
                    points,
                    useful,
                } => {
                    let points = (round(*points), round(*useful));
                    let row = (t, by.0, target.0, skill.0, points.0, points.1);
                    all.healed.push(row);
                }
                Happened::Energised {
                    target,
                    skill,
                    points,
                } => all.energised.push((t, target.0, skill.0, *points)),
                Happened::SkillBegun { by, skill, target } => {
                    let new = (t, t, by.0, target.0, skill.0, 0, End::GivenUp);
                    all.used.extend(open.insert((*by, *skill), new));
                }
                Happened::SkillGivenUp { by, skill } => {
                    all.close(&mut open, *by, *skill, t, End::GivenUp);
                }
                Happened::Paid { by, skill, energy } => {
                    if let Some(it) = open.get_mut(&(*by, *skill)) {
                        it.5 = *energy;
                    }
                }
                Happened::SkillUsed { by, skill, target } => {
                    // The attacks of spirits do not begin
                    open.entry((*by, *skill)).or_insert((
                        t,
                        t,
                        by.0,
                        target.0,
                        skill.0,
                        0,
                        End::Done,
                    ));
                    all.close(&mut open, *by, *skill, t, End::Done);
                }
                Happened::SkillFailed { by, skill, .. } => {
                    all.close(&mut open, *by, *skill, t, End::Failed);
                }
                Happened::Interrupted {
                    target,
                    by,
                    skill,
                    because,
                } => {
                    all.interrupted
                        .push((t, by.0, target.0, skill.0, because.0));
                    all.close(&mut open, *target, *skill, t, End::Interrupted);
                }
                Happened::KnockedDown { target, by, lasts } => {
                    all.knocked_down.push((t, by.0, target.0, millis(*lasts)));
                    all.close(&mut open, *target, NONE, t, End::KnockedDown);
                }
                Happened::Attacks { by, target } => {
                    // An attack skill begins at the same moment
                    let is_skill = open.iter().any(|((it, _), own)| it == by && own.0 == t);
                    if !is_skill {
                        all.attacks.push((t, by.0, target.map_or(0, |it| it.0)));
                    }
                }
                Happened::ShotLost { by, target, .. } => {
                    all.lost_shots.push((t, by.0, target.0));
                }
                Happened::Died(id) => {
                    all.died.push((t, id.0));
                    all.close(&mut open, *id, NONE, t, End::Died);
                }
                Happened::Revived(id) => all.revived.push((t, id.0)),
                Happened::TookWeaponSet(set) => all.sets.push((t, set.number())),
                _ => {}
            }
        }
        all.used.extend(open.into_values());
        all.used.sort_by_key(|it| (it.0, it.2));
        all
    }

    /// They were only seen with the next look.
    fn recharges_begin_with_uses(&mut self) {
        let ends = self.used.iter().map(|it| (it.2, it.4, it.1));
        let ends: BTreeSet<_> = ends.collect();
        for (from, _, member, skill) in &mut self.recharging {
            let looked = from.saturating_sub(millis(EVERY));
            let mut near = ends.range((*member + 1, *skill, looked)..=(*member + 1, *skill, *from));
            if let Some((.., end)) = near.next_back() {
                *from = *end;
            }
        }
    }

    /// The use of a skill is over, or with [`NONE`] that of every skill of somebody.
    fn close(
        &mut self,
        open: &mut BTreeMap<(AgentId, SkillId), Use>,
        by: AgentId,
        skill: SkillId,
        at: u64,
        end: End,
    ) {
        let is_it = |own: &(AgentId, SkillId)| own.0 == by && (skill == NONE || own.1 == skill);
        let over: Vec<_> = open.keys().filter(|own| is_it(own)).copied().collect();
        for mut it in over.iter().filter_map(|own| open.remove(own)) {
            (it.1, it.6) = (at, end);
            self.used.push(it);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use gw_core::{Command, Control, MapId, Position, Session, SkillSlot};
    use gw_sim::fight::{Aim, DamageKind, Deed, Does, Fighter, SkillKind, Stay, To};
    use gw_sim::{Character, Effect, Foe, Map, Scenario, SimSkill};

    const PLAYER: AgentId = AgentId(1);
    const FOE: AgentId = AgentId(9);
    const STRIKE: SkillId = SkillId(7);
    const SHOUT: SkillId = SkillId(8);

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    fn begun(by: AgentId, skill: SkillId) -> Happened {
        let target = FOE;
        Happened::SkillBegun { by, skill, target }
    }

    fn used(by: AgentId, skill: SkillId) -> Happened {
        let target = FOE;
        Happened::SkillUsed { by, skill, target }
    }

    fn read(log: &[(u64, Happened)]) -> Details {
        let log = log.iter().map(|(t, what)| Entry {
            at: Duration::from_millis(*t),
            what: what.clone(),
        });
        Details::of_log(&log.collect::<Vec<_>>())
    }

    #[test]
    fn a_use_goes_from_its_beginning_to_its_end() {
        let paid = Happened::Paid {
            by: PLAYER,
            skill: STRIKE,
            energy: 10,
        };
        let stopped = Happened::Interrupted {
            target: FOE,
            by: PLAYER,
            skill: STRIKE,
            because: SHOUT,
        };
        let details = read(&[
            (1_000, begun(PLAYER, STRIKE)),
            (1_000, paid),
            // In the middle of the other one, which goes on
            (1_500, begun(PLAYER, SHOUT)),
            (1_500, used(PLAYER, SHOUT)),
            (1_800, begun(FOE, STRIKE)),
            (2_000, used(PLAYER, STRIKE)),
            (2_100, stopped),
        ]);
        let uses: Vec<_> = details
            .used
            .iter()
            .map(|it| (it.0, it.1, it.2, it.4, it.5, it.6))
            .collect();
        let of = |by: AgentId, skill: SkillId| (by.0, skill.0);
        let (own, shout, other) = (of(PLAYER, STRIKE), of(PLAYER, SHOUT), of(FOE, STRIKE));
        let expected = [
            (1_000, 2_000, own.0, own.1, 10, End::Done),
            (1_500, 1_500, shout.0, shout.1, 0, End::Done),
            (1_800, 2_100, other.0, other.1, 0, End::Interrupted),
        ];
        assert_eq!(uses, expected);
        let interrupted = [(2_100, PLAYER.0, FOE.0, STRIKE.0, SHOUT.0)];
        assert_eq!(details.interrupted, interrupted);
    }

    #[test]
    fn whoever_dies_or_falls_loses_the_skill_that_it_was_using() {
        let falls = Happened::KnockedDown {
            target: PLAYER,
            by: FOE,
            lasts: seconds(2),
        };
        let given_up = Happened::SkillGivenUp {
            by: PLAYER,
            skill: STRIKE,
        };
        let details = read(&[
            (1_000, begun(PLAYER, STRIKE)),
            (1_400, falls),
            (5_000, begun(PLAYER, STRIKE)),
            (5_300, given_up),
            (6_000, begun(PLAYER, STRIKE)),
            (6_700, Happened::Died(PLAYER)),
        ]);
        let ends: Vec<_> = details.used.iter().map(|it| (it.1, it.6)).collect();
        let expected = [
            (1_400, End::KnockedDown),
            (5_300, End::GivenUp),
            (6_700, End::Died),
        ];
        assert_eq!(ends, expected);
    }

    #[test]
    fn an_attack_skill_is_not_counted_as_an_attack_with_the_weapon() {
        let attacks = || Happened::Attacks {
            by: PLAYER,
            target: Some(FOE),
        };
        let details = read(&[
            (1_000, attacks()),
            (3_000, begun(PLAYER, STRIKE)),
            (3_000, attacks()),
            (4_000, used(PLAYER, STRIKE)),
        ]);
        assert_eq!(details.attacks, [(1_000, PLAYER.0, FOE.0)]);
    }

    /// A hex of 4 seconds that recharges for 6, and one that costs more than there is.
    #[test]
    fn effects_and_recharges_have_their_real_length() {
        let leaves = Deed::new(Does::Leaves(Stay::new(seconds(4))), To::Target);
        let hurts = Deed::new(Does::Damage(1, Some(DamageKind::Fire)), To::Target);
        let hex = SimSkill::new(7, Effect::Nothing)
            .range(1_000.0)
            .recharge(seconds(6))
            .energy(5)
            .does(SkillKind::Hex, Aim::Foe, [leaves]);
        let dear = SimSkill::new(8, Effect::Nothing)
            .range(1_000.0)
            .energy(200)
            .does(SkillKind::Spell, Aim::Foe, [hurts]);
        let fighter = || Fighter::new(20).weapon((0, 0), DamageKind::Physical, seconds(2));
        let foe = Foe::at(900.0, 0.0).health(5_000).fighter(fighter());
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
        let player = Character::new().health(5_000).energy(50);
        let player = player.fighter(fighter()).skill(hex).skill(dear);
        let sim = Scenario::new(map).player(player).start();
        let journey = Arc::new(Mutex::new(journey::Journey::new(None, &[])));
        let watched = watch(&sim, 1, journey);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let foe = sim.world(|world| world.foes()[0].id);
        let slot = SkillSlot::new(1).unwrap();
        let target = Some(foe);
        session.send(Command::UseSkill { slot, target }).unwrap();
        session.sleep(seconds(10)).unwrap();

        let details = super::read(&sim, &watched, [].iter()).unwrap();
        let (from, to, on, by, skill, condition) = details.on[0];
        assert_eq!((on, by, skill, condition), (foe.0, PLAYER.0, 7, None));
        assert!((3_900..=4_100).contains(&(to - from)), "{:?}", details.on);
        let (from, to, member, skill) = details.recharging[0];
        assert_eq!((member, skill), (0, 7));
        assert_eq!(to - from, 6_000);
        assert_eq!(from, details.used[0].1);
        // All the time, and it is never the other one
        let unpaid = &details.unpaid;
        assert!(unpaid.len() == 1 && unpaid[0].3 == 8, "{unpaid:?}");
        assert!(unpaid[0].1 - unpaid[0].0 >= 9_800, "{unpaid:?}");
        assert!(!details.awake.is_empty());
    }
}
