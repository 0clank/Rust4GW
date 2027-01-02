//! Puts the party together: which heroes, in which order, with which builds.

use std::collections::HashSet;
use std::time::Duration;

use gw_core::{
    Build, Command, Error, HeroBehaviour, HeroId, HeroIndex, MapId, Member, Party, Profession,
    Result, Session, SkillSlot,
};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::builds::{PAUSE, check_outpost, comes_true, load_build, name};
use crate::client::{MemoryResult, unreadable};
use crate::henchmen::{hire, kick_henchman};
use crate::wait::{read_patiently, try_send};

// GWA2_Assembly.au3: $AREA_INFO_STRUCT_TEMPLATE
mod area {
    pub const MAX_PARTY_SIZE: u32 = 0x1C;
    // GWA2.au3: GetAreaInfoByID
    pub const STRIDE: u32 = 0x7C;
}

/// More than any party has.
pub(crate) const MAX_LIMIT: u32 = 100;

/// Every hero that the character has.
// From the public headers of GWCA, as Py4GW_Reforged_Native has them: include/GW/context/world.h, hero_info, and hero.h, HeroInfo
mod own {
    pub const LIST: u32 = 0x594;
    pub const COUNT: u32 = LIST + 8;
    /// Of each in numbers of 4 bytes. The first is its ID.
    pub const SIZE: usize = 0x78 / 4;
    /// More than this means that what was read is not the number.
    pub const MOST: u32 = 100;
}

impl<M: Memory> GameClient<M> {
    pub(crate) fn read_own_heroes(&self) -> Result<Vec<HeroId>> {
        self.check_loaded()?;
        let what = "the heroes of the character";
        let number = |offset| self.read_chain(&[0, 0x18, 0x2C, offset]);
        let read = || -> MemoryResult<_> { Ok((number(own::LIST)?, number(own::COUNT)?)) };
        let (address, count) = read().map_err(unreadable(what))?;
        if count > own::MOST || (count > 0 && address == 0) {
            return Err(Error::Unreadable(format!(
                "{what}: {count} at {address:#x}"
            )));
        }
        let heroes = self.read_list::<{ own::SIZE }>(address, count as usize);
        let heroes = heroes.map_err(unreadable(what))?;
        Ok(heroes.into_iter().map(|[id, ..]| HeroId(id)).collect())
    }

    // Utils-Party.au3: MapPartySize
    pub(crate) fn read_party_limit(&self, map: MapId) -> Result<Option<u32>> {
        let what = format!("the party size of map {map}");
        let missing = || Error::Unreadable(format!("{what}: there is no such map"));
        let entry = map.0.checked_mul(area::STRIDE).ok_or_else(missing)?;
        let offset = entry.checked_add(area::MAX_PARTY_SIZE);
        let address = offset
            .and_then(|offset| self.addresses.area_info.checked_add(offset))
            .ok_or_else(missing)?;
        let read = || -> MemoryResult<_> {
            match self.memory.read_u32(address)? {
                0 => Ok(None),
                limit if limit > MAX_LIMIT => Err(MemoryError::Read { address, size: 4 }),
                limit => Ok(Some(limit)),
            }
        };
        read().map_err(unreadable(&what))
    }
}

/// A place in the team.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeroPlan {
    /// The first of these that joins.
    pub heroes: Vec<HeroId>,
    /// If none of `heroes` joins: any hero of this profession that no plan names. Mercenary heroes are not tried, as their
    /// profession is not known.
    pub profession: Option<Profession>,
    /// `None`: what the hero has.
    pub build: Option<Build>,
    /// If the build needs a skill that the account does not have, the hero keeps what it had, and that is no problem.
    pub build_is_optional: bool,
    /// `None`: what the hero has.
    pub behaviour: Option<HeroBehaviour>,
    /// The hero does not use these by itself. The other slots stay as they are.
    pub disabled_skills: Vec<SkillSlot>,
}

impl HeroPlan {
    pub fn new(hero: HeroId) -> Self {
        Self {
            heroes: vec![hero],
            ..Self::default()
        }
    }

    pub fn build(mut self, build: Build) -> Self {
        self.build = Some(build);
        self
    }
}

/// What became of a [`HeroPlan`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The hero is there. The index is lower than that of the plan if an earlier hero did not join.
    Taken {
        hero: HeroId,
        index: HeroIndex,
    },
    NotJoined,
    /// The party was full before its turn, as on maps for small parties.
    NoRoom,
}

/// What [`set_up_heroes`] has reached.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Team {
    /// One for each plan, in the same order.
    pub places: Vec<Place>,
    /// Each names the hero. They were also reported as warnings.
    pub problems: Vec<Error>,
}

impl Team {
    /// Everyone is there, with everything that was planned.
    pub fn is_complete(&self) -> bool {
        let is_taken = |place: &Place| matches!(place, Place::Taken { .. });
        self.problems.is_empty() && self.places.iter().all(is_taken)
    }
}

/// How many can be in a party where the player is now, with the player. 8 if the game does not say.
// Utils-Party.au3: MapPartySize
pub fn party_limit(session: &Session) -> Result<u32> {
    let limit = read_patiently(session, || session.party_limit(session.map()?.id))?;
    Ok(limit.unwrap_or(8))
}

/// Makes the party consist of the player and these heroes, in this order, and gives each its build, behaviour and skills that
/// are switched off. Only in outposts. An empty list leaves the player alone.
///
/// What is right already is left alone: heroes that are in the party in the right order stay, and builds that fit are not
/// loaded again. As in the original, a hero that does not join or whose build does not load does not end it: it is in
/// [`Team::problems`], and the caller decides. Heroes for whom the map has no room are left out without a problem.
// Utils-Party.au3: EnsureTeamForCurrentMap, SetupHeroesOfTeam
pub fn set_up_heroes(session: &Session, plans: &[HeroPlan]) -> Result<Team> {
    gather_heroes(session, plans, false)
}

/// The same, and then henchmen fill the party up to `size`, see [`hire`].
pub fn set_up_party(
    session: &Session,
    plans: &[HeroPlan],
    size: usize,
    henchmen: &[Profession],
) -> Result<Team> {
    let team = gather_heroes(session, plans, true)?;
    hire(session, size, henchmen)?;
    Ok(team)
}

/// `keeps_henchmen`: those who are there already stay, as long as the heroes have room.
fn gather_heroes(session: &Session, plans: &[HeroPlan], keeps_henchmen: bool) -> Result<Team> {
    check_outpost(session, "the party")?;
    let mut team = Team::default();
    let slots = gather(session, plans, keeps_henchmen)?;

    let party = read_patiently(session, || session.party())?;
    for (number, slot) in slots.into_iter().enumerate() {
        let place = match slot {
            Slot::Open => Place::NoRoom,
            Slot::Failed => Place::NotJoined,
            Slot::Taken(hero) => place_of(&party, hero)
                .map_or(Place::NotJoined, |index| Place::Taken { hero, index }),
        };
        if place == Place::NotJoined {
            let names = candidates(plans, number).into_iter().map(hero_name);
            let names: Vec<String> = names.collect();
            team.problem(
                session,
                Error::Failed(format!(
                    "{} did not join the party and may not be unlocked",
                    names.join(" or ")
                )),
            );
        }
        team.places.push(place);
    }
    for (plan, place) in plans.iter().zip(team.places.clone()) {
        let Place::Taken { index, .. } = place else {
            continue;
        };
        if let Some(build) = &plan.build {
            let of = Member::Hero(index);
            match plan.build_is_optional {
                true => team.keep_going(session, load_or_keep(session, of, build))?,
                false => team.keep_going(session, load_build(session, of, build))?,
            }
        }
        if !plan.disabled_skills.is_empty() {
            let switched = switch_skills(session, index, &plan.disabled_skills, false);
            team.keep_going(session, switched)?;
        }
        if let Some(behaviour) = plan.behaviour {
            team.keep_going(session, set_behaviour(session, index, behaviour))?;
        }
    }
    Ok(team)
}

/// Loads a build, or what the hero has if the account does not have all of its skills.
fn load_or_keep(session: &Session, of: Member, wanted: &Build) -> Result<()> {
    let has = read_patiently(session, || session.build(of))?;
    match load_build(session, of, wanted) {
        Err(Error::CommandLost(why)) => {
            let who = name(session, of)?;
            session.info(format!("{who} keeps its own skills: {why}"));
            load_build(session, of, &has)
        }
        result => result,
    }
}

impl Team {
    fn problem(&mut self, session: &Session, error: Error) {
        session.warn(error.to_string());
        self.problems.push(error);
    }

    /// Notes what only concerns one hero, and passes on everything else.
    fn keep_going(&mut self, session: &Session, result: Result<()>) -> Result<()> {
        match result {
            Err(
                error @ (Error::Failed(_)
                | Error::CommandLost(_)
                | Error::Unreadable(_)
                | Error::Timeout { .. }),
            ) => self.problem(session, error),
            result => return result,
        }
        Ok(())
    }
}

/// What happens to a plan while the heroes gather.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    /// Not its turn yet.
    Open,
    Taken(HeroId),
    Failed,
}

/// Gets the heroes into the party, as many as there is room for.
fn gather(session: &Session, plans: &[HeroPlan], keeps_henchmen: bool) -> Result<Vec<Slot>> {
    let limit = party_limit(session)? as usize;
    let party = read_patiently(session, || session.party())?;
    let is_ours = keeps_henchmen || party.henchmen.is_empty();
    let mut kept = keep(plans, &party).filter(|_| is_ours);
    loop {
        let from_scratch = kept.is_none();
        if from_scratch {
            leave_party(session)?;
        }
        let mut slots = kept.take().unwrap_or_else(|| vec![Slot::Open; plans.len()]);
        if add_missing(session, plans, limit, &mut slots)? {
            // Utils-Party.au3: SetupHeroesOfTeam. A new hero cannot be changed at once
            session.sleep_about(Duration::from_millis(500))?;
        }
        let party = read_patiently(session, || session.party())?;
        // One that joined late, or in place of one that did not join before, comes after the others
        if from_scratch || is_in_order(&slots, &party) {
            return Ok(slots);
        }
        session.info("The heroes are not in the right order, starting again");
    }
}

fn is_in_order(slots: &[Slot], party: &Party) -> bool {
    let wanted = slots.iter().filter_map(|slot| match slot {
        Slot::Taken(hero) => Some(*hero),
        Slot::Open | Slot::Failed => None,
    });
    wanted.eq(party.heroes.iter().map(|hero| hero.hero))
}

/// The plans with the heroes that are there already. `None` if there is another player or hero, or the order is wrong.
fn keep(plans: &[HeroPlan], party: &Party) -> Option<Vec<Slot>> {
    if party.players != 1 {
        return None;
    }
    let mut there = party.heroes.iter().peekable();
    let slots = (0..plans.len()).map(|number| {
        let candidates = candidates(plans, number);
        let hero = there.next_if(|hero| candidates.contains(&hero.hero));
        hero.map_or(Slot::Open, |hero| Slot::Taken(hero.hero))
    });
    let slots = slots.collect();
    there.next().is_none().then_some(slots)
}

/// Every hero that this plan can have, the best one first.
// Utils.au3: AddHeroByProfession. It may take the same hero for two plans
fn candidates(plans: &[HeroPlan], number: usize) -> Vec<HeroId> {
    let named: HashSet<HeroId> = plans
        .iter()
        .flat_map(|plan| plan.heroes.iter().copied())
        .collect();
    let plan = &plans[number];
    let of_profession = gw_data::heroes::HEROES.iter().filter(|hero| {
        plan.profession.is_some() && hero.profession == plan.profession && !named.contains(&hero.id)
    });
    let of_profession = of_profession.map(|hero| hero.id);
    plan.heroes.iter().copied().chain(of_profession).collect()
}

/// Adds a hero for each open plan until the party is full. True if one was added.
fn add_missing(
    session: &Session,
    plans: &[HeroPlan],
    limit: usize,
    slots: &mut [Slot],
) -> Result<bool> {
    // No player has more than 7 heroes, also where 12 can be in a party
    let room = limit.saturating_sub(1).min(7);
    let mut added = false;
    for number in 0..slots.len() {
        if slots[number] != Slot::Open {
            continue;
        }
        let party = read_patiently(session, || session.party())?;
        if party.heroes.len() >= room {
            break;
        }
        // A henchman goes for each hero that has no place otherwise
        if let Some(last) = party.henchmen.last().filter(|_| party.size() >= limit) {
            kick_henchman(session, last.agent)?;
        }
        slots[number] = Slot::Failed;
        for hero in candidates(plans, number) {
            if !slots.contains(&Slot::Taken(hero)) && add_hero(session, hero)? {
                slots[number] = Slot::Taken(hero);
                added = true;
                break;
            }
        }
    }
    Ok(added)
}

// Utils-Party.au3: TEAM_HERO_JOIN_TIMEOUT_MS
const JOIN_LIMIT: Duration = Duration::from_millis(2_500);
/// The original adds a hero only once.
const JOIN_ATTEMPTS: u32 = 2;

/// Adds a hero and waits until it is in the party. False if it does not join, for example because it is not unlocked or the
/// party is full.
// Utils-Party.au3: AddHeroAndWait, Utils.au3: AddRequiredHero
pub fn add_hero(session: &Session, hero: HeroId) -> Result<bool> {
    let is_there = || Ok(place_of(&session.party()?, hero).is_some());
    if read_patiently(session, is_there)? {
        return Ok(true);
    }
    for _ in 0..JOIN_ATTEMPTS {
        try_send(session, Command::AddHero(hero))?;
        if comes_true(session, JOIN_LIMIT, is_there)? {
            return Ok(true);
        }
    }
    Ok(false)
}

const LEAVE_ATTEMPTS: u32 = 3;

/// Leaves the player alone: without heroes, henchmen and other players. Does nothing if that is so already.
// GWA2.au3: LeaveParty, Utils-Party.au3: SetupHeroesOfTeam
pub fn leave_party(session: &Session) -> Result<()> {
    let is_alone = || Ok(session.party()?.size() <= 1);
    if read_patiently(session, is_alone)? {
        return Ok(());
    }
    for _ in 0..LEAVE_ATTEMPTS {
        try_send(session, Command::KickAllHeroes)?;
        try_send(session, Command::LeaveParty)?;
        session.sleep(Duration::from_millis(350))?;
        if comes_true(session, JOIN_LIMIT, is_alone)? {
            return Ok(());
        }
    }
    Err(Error::CommandLost("leaving the party".to_owned()))
}

/// Waits until the party has exactly this many members, with the player.
pub fn check_party_size(session: &Session, size: usize) -> Result<()> {
    let mut found = 0;
    let is_complete = || {
        found = session.party()?.size();
        Ok(found == size)
    };
    if comes_true(session, JOIN_LIMIT, is_complete)? {
        return Ok(());
    }
    Err(Error::Failed(format!(
        "the party has {found} members, but has to have {size}"
    )))
}

const SWITCH_LIMIT: Duration = Duration::from_secs(1);
const SWITCH_ATTEMPTS: u32 = 3;

/// Decides whether a hero uses these skills by itself. Empty slots are left out.
// Utils.au3: DisableHeroSkillSlot, EnableHeroSkillSlot, DisableAllHeroSkills
pub fn switch_skills(
    session: &Session,
    hero: HeroIndex,
    slots: &[SkillSlot],
    on: bool,
) -> Result<()> {
    let of = Member::Hero(hero);
    let wrong = || -> Result<Vec<SkillSlot>> {
        let bar = session.skillbar(of)?;
        let is_wrong = |slot: &SkillSlot| {
            let place = bar.slot(*slot);
            place.skill.is_some() && place.disabled == on
        };
        Ok(slots.iter().copied().filter(is_wrong).collect())
    };
    for _ in 0..SWITCH_ATTEMPTS {
        let slots = read_patiently(session, wrong)?;
        if slots.is_empty() {
            return Ok(());
        }
        // The same command switches on and off, so it is only sent again once the last one cannot be on its way any more
        for slot in slots {
            try_send(session, Command::ToggleHeroSkill { hero, slot })?;
            session.sleep_with_ping(PAUSE)?;
        }
        if comes_true(session, SWITCH_LIMIT, || Ok(wrong()?.is_empty()))? {
            return Ok(());
        }
    }
    let on = if on { "on" } else { "off" };
    let who = name(session, of)?;
    Err(Error::CommandLost(format!(
        "switching {on} skills of {who}"
    )))
}

const BEHAVIOUR_ATTEMPTS: u32 = 3;

/// Tells a hero to fight, guard or avoid fights. The game does not let us read whether it does, so a lost command goes
/// unnoticed.
// GWA2.au3: SetHeroBehaviour
pub fn set_behaviour(session: &Session, hero: HeroIndex, behaviour: HeroBehaviour) -> Result<()> {
    for _ in 0..BEHAVIOUR_ATTEMPTS {
        let sent = try_send(session, Command::SetHeroBehaviour { hero, behaviour })?;
        session.sleep_with_ping(PAUSE)?;
        if sent {
            return Ok(());
        }
    }
    let who = name(session, Member::Hero(hero))?;
    Err(Error::CommandLost(format!(
        "setting the behaviour of {who}"
    )))
}

/// The hero as the user knows it.
pub(crate) fn hero_name(hero: HeroId) -> String {
    gw_data::heroes::by_id(hero).map_or_else(
        || format!("hero {hero}"),
        |hero| hero.display_name.to_owned(),
    )
}

// GWA2.au3: GetHeroNumberByHeroID
fn place_of(party: &Party, hero: HeroId) -> Option<HeroIndex> {
    let index = party.heroes.iter().position(|there| there.hero == hero)?;
    HeroIndex::new(u8::try_from(index + 1).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::skills;
    use crate::testing::{FakeGame, put};
    use crate::wait::tests::{count, play};
    use gw_core::{Control, Game, Position};
    use gw_sim::{Character, Map, Scenario, Sim, SimSkill, Value, ms};

    const NORGU: HeroId = HeroId(1);
    const GOREN: HeroId = HeroId(2);
    const KOSS: HeroId = HeroId(6);
    const MORGAHN: HeroId = HeroId(11);
    const HAYDA: HeroId = HeroId(22);

    const TOWN: MapId = MapId(55);

    #[test]
    fn the_heroes_of_the_character_are_in_a_list_of_the_game() {
        let game = FakeGame::new();
        let list = 0x9_0000;
        game.set(FakeGame::WORLD + own::LIST, list);
        game.set(FakeGame::WORLD + own::COUNT, 2);
        // Each has 120 bytes, and begins with its ID
        let mut heroes = vec![0; 240];
        put(&mut heroes, 0, GOREN.0.to_le_bytes());
        put(&mut heroes, 120, KOSS.0.to_le_bytes());
        game.add(list, &heroes);
        assert_eq!(game.client().own_heroes(), Ok(vec![GOREN, KOSS]));
        game.set(FakeGame::WORLD + own::COUNT, 70_000);
        assert!(game.client().own_heroes().is_err());
    }

    fn town() -> Map {
        Map::outpost(TOWN, Position::default())
    }

    fn index(number: u8) -> HeroIndex {
        HeroIndex::new(number).unwrap()
    }

    fn slot(number: u8) -> SkillSlot {
        SkillSlot::new(number).unwrap()
    }

    fn character(profession: Profession) -> Character {
        let first = 100 * profession as u32;
        let skills = (0..8).map(|slot| SimSkill::damage(first + slot, 10));
        skills.fold(
            Character::new().professions(profession, None),
            Character::skill,
        )
    }

    /// Norgu, Goren, Koss, Morgahn and Hayda are unlocked, and nobody is in the party.
    fn unlocked(map: Map) -> Scenario {
        Scenario::new(map)
            .player(character(Profession::Mesmer))
            .available(NORGU, character(Profession::Mesmer))
            .available(GOREN, character(Profession::Warrior))
            .available(KOSS, character(Profession::Warrior))
            .available(MORGAHN, character(Profession::Paragon))
            .available(HAYDA, character(Profession::Paragon))
    }

    fn plans(heroes: &[HeroId]) -> Vec<HeroPlan> {
        heroes.iter().copied().map(HeroPlan::new).collect()
    }

    fn heroes(sim: &Sim) -> Vec<HeroId> {
        let party = sim.party().unwrap();
        party.heroes.iter().map(|hero| hero.hero).collect()
    }

    fn taken(hero: HeroId, number: u8) -> Place {
        let index = index(number);
        Place::Taken { hero, index }
    }

    fn is_add(command: &Command) -> bool {
        matches!(command, Command::AddHero(_))
    }

    fn is_kick(command: &Command) -> bool {
        matches!(command, Command::KickAllHeroes)
    }

    fn is_toggle(command: &Command) -> bool {
        matches!(command, Command::ToggleHeroSkill { .. })
    }

    /// Koss guards with a build. Morgahn avoids fights, and does not use the skills 1 and 5 by himself.
    fn two_heroes() -> Vec<HeroPlan> {
        let build = Build {
            primary: Profession::Warrior,
            secondary: Some(Profession::Monk),
            attributes: vec![(gw_core::AttributeId(18), 12)],
            skills: skills(700),
        };
        vec![
            HeroPlan {
                behaviour: Some(HeroBehaviour::Guard),
                ..HeroPlan::new(KOSS).build(build)
            },
            HeroPlan {
                behaviour: Some(HeroBehaviour::Avoid),
                disabled_skills: vec![slot(1), slot(5)],
                ..HeroPlan::new(MORGAHN)
            },
        ]
    }

    fn check_two_heroes(sim: &Sim, team: &Team) {
        assert_eq!(team.places, [taken(KOSS, 1), taken(MORGAHN, 2)]);
        assert_eq!(team.problems, []);
        assert_eq!(heroes(sim), [KOSS, MORGAHN]);
        let koss = sim.build(Member::Hero(index(1))).unwrap();
        assert_eq!(koss.skills, skills(700));
        assert_eq!(koss.rank(gw_core::AttributeId(18)), 12);
        let morgahn = sim.skillbar(Member::Hero(index(2))).unwrap();
        let disabled = morgahn.slots.map(|slot| slot.disabled);
        let (off, on) = (true, false);
        assert_eq!(disabled, [off, on, on, on, off, on, on, on]);
        let behaviour = |hero| sim.world(|world| world.behaviour(hero));
        assert_eq!(behaviour(KOSS), Some(HeroBehaviour::Guard));
        assert_eq!(behaviour(MORGAHN), Some(HeroBehaviour::Avoid));
    }

    #[test]
    fn a_hero_keeps_its_skills_if_the_account_does_not_have_those_of_an_optional_build() {
        let plan = |skills, is_optional| {
            let build = Build {
                primary: Profession::Warrior,
                secondary: None,
                attributes: Vec::new(),
                skills,
            };
            vec![HeroPlan {
                build_is_optional: is_optional,
                ..HeroPlan::new(KOSS).build(build)
            }]
        };
        let own = skills(100 * Profession::Warrior as u32);
        for (wanted, is_optional, has, problems) in [
            (skills(5_000), true, [own[0], own[1]], 0),
            (skills(5_000), false, [None, skills(5_000)[1]], 1),
            (skills(900), true, [skills(900)[0], skills(900)[1]], 0),
        ] {
            let sim = unlocked(town()).lacks(gw_core::SkillId(5_000)).start();
            let team = set_up_heroes(&play(&sim), &plan(wanted, is_optional)).unwrap();
            assert_eq!(team.problems.len(), problems);
            let koss = sim.build(Member::Hero(index(1))).unwrap();
            assert_eq!(koss.skills[..2], has);
        }
    }

    #[test]
    fn henchmen_fill_the_party_and_make_room_for_heroes() {
        use Profession::{Elementalist, Monk, Ritualist};
        let henchmen = [Elementalist, Monk, Ritualist, Elementalist];
        let town = henchmen.iter().zip(1..).fold(
            town().party_limit(4),
            |town, (profession, number): (_, u32)| {
                let henchman = Character::new().professions(*profession, None);
                town.henchman(&format!("Number {number}"), henchman)
            },
        );
        let sim = unlocked(town).start();
        let session = play(&sim);
        let wanted = [Monk, Ritualist, Elementalist];
        let there = |sim: &Sim| {
            let henchmen = sim.party().unwrap().henchmen;
            let professions = henchmen.iter().filter_map(|it| it.profession);
            // They stay in the order in which they joined, which does not matter
            let mut professions: Vec<_> = professions.collect();
            professions.sort_by_key(|it| *it as u32);
            professions
        };
        set_up_party(&session, &[], 4, &wanted).unwrap();
        assert_eq!(there(&sim), [Monk, Elementalist, Ritualist]);

        let team = set_up_party(&session, &plans(&[KOSS]), 4, &wanted).unwrap();
        assert_eq!((heroes(&sim), team.is_complete()), (vec![KOSS], true));
        assert_eq!(there(&sim), [Monk, Ritualist]);
        // Nothing is left to do
        let sent = sim.commands().len();
        set_up_party(&session, &plans(&[KOSS]), 4, &wanted).unwrap();
        assert_eq!(sim.commands().len(), sent);

        // Who wants heroes only gets heroes only
        set_up_heroes(&session, &plans(&[KOSS])).unwrap();
        assert_eq!((heroes(&sim), there(&sim)), (vec![KOSS], vec![]));
    }

    #[test]
    fn a_whole_team_replaces_the_party() {
        let scenario = unlocked(town()).hero(HeroId(3), character(Profession::Monk));
        let sim = scenario.start();
        let team = set_up_heroes(&play(&sim), &two_heroes()).unwrap();
        assert!(team.is_complete());
        check_two_heroes(&sim, &team);
    }

    #[test]
    fn lost_commands_are_sent_again() {
        let scenario = unlocked(town()).hero(HeroId(3), character(Profession::Monk));
        let sim = scenario.start();
        sim.world(|world| {
            world.lose_next_of(1, is_kick);
            world.lose_next_of(1, is_add);
            world.lose_next_of(1, is_toggle);
        });
        let team = set_up_heroes(&play(&sim), &two_heroes()).unwrap();
        check_two_heroes(&sim, &team);
    }

    #[test]
    fn nothing_is_sent_for_a_team_that_is_right() {
        let sim = unlocked(town()).start();
        let mut plans = two_heroes();
        set_up_heroes(&play(&sim), &plans).unwrap();
        // The behaviour cannot be read, so it is always sent
        for plan in &mut plans {
            plan.behaviour = None;
        }
        let before = sim.commands().len();
        let team = set_up_heroes(&play(&sim), &plans).unwrap();
        assert!(team.is_complete());
        assert_eq!(sim.commands().len(), before);
    }

    #[test]
    fn only_the_missing_heroes_are_added_at_the_end() {
        let scenario = Scenario::new(town())
            .hero(NORGU, character(Profession::Mesmer))
            .available(KOSS, character(Profession::Warrior));
        let sim = scenario.start();
        let team = set_up_heroes(&play(&sim), &plans(&[NORGU, KOSS])).unwrap();
        assert!(team.is_complete());
        assert_eq!(heroes(&sim), [NORGU, KOSS]);
        assert_eq!((count(&sim, is_kick), count(&sim, is_add)), (0, 1));
    }

    #[test]
    fn heroes_in_the_wrong_order_are_put_in_the_right_one() {
        // Koss and Norgu change places. In the second party Goren is missing between them
        for (first, second) in [(NORGU, KOSS), (KOSS, NORGU)] {
            let scenario = Scenario::new(town())
                .hero(first, character(Profession::Warrior))
                .hero(second, character(Profession::Warrior))
                .available(GOREN, character(Profession::Warrior));
            let sim = scenario.start();
            let team = set_up_heroes(&play(&sim), &plans(&[KOSS, GOREN, NORGU])).unwrap();
            assert!(team.is_complete());
            assert_eq!(heroes(&sim), [KOSS, GOREN, NORGU]);
        }
    }

    #[test]
    fn a_hero_that_is_not_unlocked_is_named_and_the_others_join() {
        let sim = unlocked(town()).start();
        // Dunkoro
        let wanted = plans(&[NORGU, HeroId(7), KOSS]);
        let team = set_up_heroes(&play(&sim), &wanted).unwrap();
        // Koss is the third in the plan and the second in the party
        let expected = [taken(NORGU, 1), Place::NotJoined, taken(KOSS, 2)];
        assert_eq!(team.places, expected);
        assert!(!team.is_complete());
        assert_eq!(team.problems.len(), 1);
        let problem = team.problems[0].to_string();
        assert!(problem.contains("Dunkoro"), "{problem}");

        // The next time the two others stay
        let kicked = count(&sim, is_kick);
        let team = set_up_heroes(&play(&sim), &wanted).unwrap();
        assert_eq!(team.places, expected);
        assert_eq!(count(&sim, is_kick), kicked);
    }

    #[test]
    fn a_profession_stands_in_for_a_missing_hero() {
        let sim = unlocked(town()).start();
        // Tahlkora is missing. General Morgahn would be the first Paragon, but the second plan names him
        let any_paragon = HeroPlan {
            profession: Some(Profession::Paragon),
            ..HeroPlan::new(HeroId(3))
        };
        let plans = [any_paragon, HeroPlan::new(MORGAHN)];
        let team = set_up_heroes(&play(&sim), &plans).unwrap();
        assert_eq!(team.places, [taken(HAYDA, 1), taken(MORGAHN, 2)]);
        assert_eq!(team.problems, []);
    }

    #[test]
    fn a_small_map_takes_as_many_as_it_can() {
        let sim = unlocked(town().party_limit(4)).start();
        // Dunkoro is not unlocked, so the next one gets his place
        let wanted = plans(&[HeroId(7), NORGU, GOREN, KOSS, MORGAHN]);
        let team = set_up_heroes(&play(&sim), &wanted).unwrap();
        let expected = [
            Place::NotJoined,
            taken(NORGU, 1),
            taken(GOREN, 2),
            taken(KOSS, 3),
            Place::NoRoom,
        ];
        assert_eq!(team.places, expected);
        // Having no room is not a problem, and nobody knocks at a full party
        assert_eq!(team.problems.len(), 1);
        let morgahn = |command: &Command| *command == Command::AddHero(MORGAHN);
        assert_eq!(count(&sim, morgahn), 0);
    }

    #[test]
    fn a_wrong_build_is_a_problem_of_one_hero_only() {
        let sim = unlocked(town()).start();
        let mut plans = two_heroes();
        plans[1].build = plans[0].build.clone();
        let team = set_up_heroes(&play(&sim), &plans).unwrap();
        assert_eq!(team.problems.len(), 1);
        let problem = team.problems[0].to_string();
        assert!(problem.contains("General Morgahn"), "{problem}");
        // What does not depend on the build is done
        let bar = sim.skillbar(Member::Hero(index(2))).unwrap();
        assert!(bar.slots[0].disabled);
    }

    #[test]
    fn a_party_that_cannot_be_read_for_a_moment_is_waited_for() {
        let sim = unlocked(town()).start();
        sim.world(|world| {
            world.unreadable(Value::PartyLimit, ms(500));
            world.unreadable(Value::Party, ms(1_000));
            world.after(ms(1_200), |world| world.unreadable(Value::Party, ms(600)));
            world.after(ms(2_500), |world| {
                world.unreadable(Value::Skillbar, ms(9_000));
            });
        });
        let team = set_up_heroes(&play(&sim), &two_heroes()).unwrap();
        check_two_heroes(&sim, &team);
    }

    #[test]
    fn stop_ends_it_in_the_middle() {
        let sim = unlocked(town()).start();
        let control = Control::new();
        let session = Session::new(&sim, control.clone(), 1, |_| {});
        // While the first hero, who is not unlocked, is waited for
        sim.world(|world| world.after(ms(1_000), move |_| control.stop()));
        let result = set_up_heroes(&session, &plans(&[HeroId(7), KOSS]));
        assert_eq!(result, Err(Error::Stopped));
        assert!(sim.now() <= ms(1_100), "{:?}", sim.now());
        assert_eq!(heroes(&sim), []);
    }

    #[test]
    fn an_empty_team_leaves_the_player_alone() {
        let sim = Scenario::new(town())
            .hero(KOSS, character(Profession::Warrior))
            .start();
        assert!(set_up_heroes(&play(&sim), &[]).unwrap().is_complete());
        assert_eq!(heroes(&sim), []);
        check_party_size(&play(&sim), 1).unwrap();
        assert!(check_party_size(&play(&sim), 8).is_err());
    }

    #[test]
    fn heroes_that_never_leave_are_an_error() {
        let sim = Scenario::new(town())
            .hero(KOSS, character(Profession::Warrior))
            .start();
        sim.world(|world| world.lose_next_of(100, is_kick));
        let result = set_up_heroes(&play(&sim), &plans(&[NORGU]));
        assert!(matches!(result, Err(Error::CommandLost(_))), "{result:?}");
        assert_eq!(count(&sim, is_add), 0);
    }

    #[test]
    fn the_party_is_not_changed_outside_of_outposts() {
        let field = Map::explorable(MapId(200), Position::default());
        let sim = unlocked(field).start();
        assert!(set_up_heroes(&play(&sim), &plans(&[KOSS])).is_err());
        assert_eq!(sim.commands(), []);
    }

    #[test]
    fn skills_are_switched_on_again_and_empty_slots_left_out() {
        let short = Character::new()
            .professions(Profession::Warrior, None)
            .skill(SimSkill::damage(1, 1))
            .skill(SimSkill::damage(2, 1));
        let sim = Scenario::new(town()).hero(KOSS, short).start();
        let session = play(&sim);
        let all: Vec<SkillSlot> = SkillSlot::all().collect();
        let off = || {
            let bar = sim.skillbar(Member::Hero(index(1))).unwrap();
            bar.slots.iter().filter(|slot| slot.disabled).count()
        };
        switch_skills(&session, index(1), &all, false).unwrap();
        assert_eq!((off(), count(&sim, is_toggle)), (2, 2));
        switch_skills(&session, index(1), &all[..1], true).unwrap();
        assert_eq!((off(), count(&sim, is_toggle)), (1, 3));

        sim.world(|world| world.lose_next_of(100, is_toggle));
        let error = switch_skills(&session, index(1), &all, false).unwrap_err();
        assert!(error.to_string().contains("Koss"), "{error}");
    }

    #[test]
    fn the_party_limit_is_that_of_the_map() {
        let game = FakeGame::new();
        // $AREA_INFO_STRUCT_TEMPLATE: the eighth number. Maps 0, 1 and 2
        let mut maps = vec![0; 3 * 0x7C];
        put(&mut maps, 0x7C + 24, 1u32.to_le_bytes());
        put(&mut maps, 0x7C + 28, 6u32.to_le_bytes());
        put(&mut maps, 0x7C + 32, 9u32.to_le_bytes());
        game.add(FakeGame::MAPS, &maps);
        let client = game.client();
        assert_eq!(client.party_limit(MapId(1)), Ok(Some(6)));
        assert_eq!(client.party_limit(MapId(2)), Ok(None));
        for map in [3, u32::MAX] {
            assert!(client.party_limit(MapId(map)).unwrap_err().is_passing());
        }
    }
}
