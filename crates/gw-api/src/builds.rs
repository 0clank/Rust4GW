//! Builds: reads the professions, attribute points and skills of the party, and loads others.

use std::time::Duration;

use gw_core::{
    AgentId, AttributeId, Build, Command, Error, Instance, Member, Profession, Result, Session,
    SkillId,
};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};
use crate::wait::{read_patiently, try_send};

/// Professions of one member of the party.
// GWA2.au3: GetHeroProfession
mod professions {
    pub const LIST: u32 = 0x6BC;
    pub const SIZE: u32 = 0x14;
    pub const PRIMARY: u32 = 4;
    pub const SECONDARY: u32 = 8;
}

/// Attributes of one member of the party. Both lists begin with its agent.
// GWA2.au3: GetAttributeByID
mod attributes {
    pub const LIST: u32 = 0xAC;
    pub const SIZE: u32 = 0x43C;
    /// From one attribute to the next.
    pub const STRIDE: u32 = 0x14;
    /// Rank without runes of attribute 0.
    pub const RANK: u32 = 8;
    pub const RANK_WITH_RUNES: u32 = 0xC;
}

/// More than any rank: what was read is something else then.
const MAX_READ_RANK: u32 = 30;

impl<M: Memory> GameClient<M> {
    pub(crate) fn read_build(&self, of: Member) -> Result<Build> {
        let player = self.read_player_id()?;
        let (what, agent) = match of {
            Member::Player => ("the build of the player".to_owned(), player),
            Member::Hero(hero) => (
                format!("the build of hero {}", hero.number()),
                self.read_hero_agent(hero)?,
            ),
        };
        let id = |address| -> MemoryResult<_> {
            Ok(Profession::from_id(self.memory.read_u32(address)?))
        };
        let (primary, secondary) = match of {
            // Utils.au3: HeroHasTemplate. The player may not be in the list
            Member::Player => {
                let player = self.read_agent(player)?.ok_or(Error::NotLoaded)?;
                (player.primary, player.secondary)
            }
            Member::Hero(_) => {
                let entry = self.of_member(professions::LIST, professions::SIZE, agent.0);
                let read = || -> MemoryResult<_> {
                    let entry = entry?;
                    let primary = id(entry.wrapping_add(professions::PRIMARY))?;
                    Ok((primary, id(entry.wrapping_add(professions::SECONDARY))?))
                };
                read().map_err(unreadable(&what))?
            }
        };
        let primary = primary
            .ok_or_else(|| Error::Unreadable(format!("{what}: it has no profession yet")))?;

        let attributes = self.ranks(agent, attributes::RANK);
        let attributes = attributes.map_err(unreadable(&what))?;
        let skills = self.read_skillbar(of)?.slots.map(|slot| slot.skill);
        Ok(Build {
            primary,
            secondary,
            attributes,
            skills,
        })
    }

    pub(crate) fn read_full_ranks(&self, of: Member) -> Result<Vec<(AttributeId, u32)>> {
        let agent = match of {
            Member::Player => self.read_player_id()?,
            Member::Hero(hero) => self.read_hero_agent(hero)?,
        };
        let ranks = self.ranks(agent, attributes::RANK_WITH_RUNES);
        ranks.map_err(unreadable("the ranks with runes"))
    }

    /// `place` is that of attribute 0.
    fn ranks(&self, agent: AgentId, place: u32) -> MemoryResult<Vec<(AttributeId, u32)>> {
        let entry = self.of_member(attributes::LIST, attributes::SIZE, agent.0)?;
        let mut ranks = Vec::new();
        for attribute in Profession::ALL.into_iter().flat_map(Profession::attributes) {
            let offset = place + attributes::STRIDE * attribute.0;
            let address = entry.wrapping_add(offset);
            match self.memory.read_u32(address)? {
                0 => {}
                rank if rank > MAX_READ_RANK => {
                    return Err(MemoryError::Read { address, size: 4 });
                }
                rank => ranks.push((attribute, rank)),
            }
        }
        Ok(ranks)
    }

    /// Address of the entry that begins with this agent, in a list with one for each member of the party.
    fn of_member(&self, list: u32, size: u32, agent: u32) -> MemoryResult<u32> {
        let place = [0, 0x18, 0x2C, list, 0];
        let first = self.memory.follow(self.addresses.base_pointer, &place)?;
        // The heroes of other players are counted too, but may have no entry
        for index in 0..=self.hero_count()? {
            let address = first.wrapping_add(index * size);
            match self.memory.read_u32(address) {
                Ok(owner) if owner == agent => return Ok(address),
                Ok(_) | Err(MemoryError::Read { .. }) => {}
                Err(error) => return Err(error),
            }
        }
        Err(MemoryError::Read {
            address: first,
            size: size as usize,
        })
    }
}

/// Whether someone who has `current` needs nothing changed to play `wanted`.
///
/// The primary attribute may be higher, as points that are left are put there. Other attributes that `wanted` does not name
/// do not matter, and neither does the second profession if it names none.
// Utils.au3: HeroHasTemplate
pub fn fits(current: &Build, wanted: &Build) -> bool {
    current.primary == wanted.primary
        && (wanted.secondary.is_none() || wanted.secondary == current.secondary)
        && current.skills == wanted.skills
        && wanted.attributes.iter().all(|(attribute, _)| {
            let (has, needs) = (current.rank(*attribute), goal(wanted, *attribute));
            has == needs || *attribute == wanted.primary.primary_attribute() && has > needs
        })
}

/// The rank to reach.
// GWA2.au3: LoadAttributes
fn goal(wanted: &Build, attribute: AttributeId) -> u32 {
    wanted.rank(attribute).min(Build::MAX_RANK)
}

/// Loads a build in an outpost: second profession, attributes, skills. Does nothing if it is there already.
///
/// If the points are not enough for all attributes, the skills are loaded anyway, and then it is an error.
// GWA2.au3: LoadSkillTemplate, LoadAttributes, Utils.au3: LoadSkillTemplateIfNeeded.
// Left out: without a second profession in the build, the original gives heroes Monk to clear the attributes of the one they
// have. It can be read, so its attributes are cleared as for the player.
pub fn load_build(session: &Session, of: Member, wanted: &Build) -> Result<()> {
    let who = name(session, of)?;
    let current = read_patiently(session, || session.build(of))?;
    if current.primary != wanted.primary {
        return Err(Error::Failed(format!(
            "the build for {who} needs the profession {}, not {}",
            wanted.primary.name(),
            current.primary.name()
        )));
    }
    if fits(&current, wanted) {
        return Ok(());
    }
    check_outpost(session, &format!("the build of {who}"))?;
    session.info(format!("Loading the build of {who}"));

    if let Some(to) = wanted.secondary {
        change_second_profession(session, of, &who, to)?;
    }
    let short = set_ranks(session, of, wanted)?;
    load_skills(session, of, &who, wanted)?;
    if short.is_empty() {
        Ok(())
    } else {
        Err(Error::Failed(format!(
            "the build of {who} is not complete, attribute points may be missing: {}",
            short.join(", ")
        )))
    }
}

/// How the user knows this member of the party.
pub(crate) fn name(session: &Session, of: Member) -> Result<String> {
    let Member::Hero(index) = of else {
        return Ok("the player".to_owned());
    };
    let party = read_patiently(session, || session.party())?;
    let hero = party.hero(index).ok_or_else(|| {
        let number = index.number();
        Error::Failed(format!("there is no hero {number} in the party"))
    })?;
    Ok(crate::teams::hero_name(hero.hero))
}

/// Teams and builds can only be changed in outposts.
pub(crate) fn check_outpost(session: &Session, what: &str) -> Result<()> {
    match read_patiently(session, || session.map())?.instance {
        Instance::Outpost => Ok(()),
        _ => Err(Error::Failed(format!(
            "{what} can only be changed in an outpost"
        ))),
    }
}

const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// Between two commands of the same kind.
// GWA2.au3: LoadAttributes, EmptyAttributes
pub(crate) const PAUSE: Duration = Duration::from_millis(50);

/// Together the 8 s of the original.
// GWA2.au3: LoadAttributes
const PROFESSION_LIMIT: Duration = Duration::from_secs(2);
const PROFESSION_ATTEMPTS: u32 = 4;

fn change_second_profession(
    session: &Session,
    of: Member,
    who: &str,
    to: Profession,
) -> Result<()> {
    let is_there = || Ok(session.build(of)?.secondary == Some(to));
    if read_patiently(session, is_there)? {
        return Ok(());
    }
    for _ in 0..PROFESSION_ATTEMPTS {
        try_send(session, Command::ChangeSecondProfession { of, to })?;
        if comes_true(session, PROFESSION_LIMIT, is_there)? {
            return Ok(());
        }
    }
    Err(Error::CommandLost(format!(
        "changing the second profession of {who} to {}, which may not be unlocked",
        to.name()
    )))
}

/// Waits for the effect of a command. False if it does not come in time.
pub(crate) fn comes_true(
    session: &Session,
    limit: Duration,
    done: impl FnMut() -> Result<bool>,
) -> Result<bool> {
    match session.wait_until("a command", limit, LOOK_AGAIN, done) {
        Ok(()) => Ok(true),
        Err(Error::Timeout { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

const RANKS_LIMIT: Duration = Duration::from_secs(1);
const RANKS_ATTEMPTS: u32 = 4;
/// The attempt that begins with all ranks at 0, counted from 0. The ones before only send what is needed.
const CLEAR_ATTEMPT: u32 = 2;

/// Gives every attribute of both professions its rank, and puts points that are left into the primary one. Says what did not
/// reach its rank.
// GWA2.au3: LoadAttributes, EmptyAttributes. They lower and raise each attribute 12 times without looking. Here only what is
// needed is sent, and what was lost is sent again
fn set_ranks(session: &Session, of: Member, wanted: &Build) -> Result<Vec<String>> {
    let mut ranks = ranks(&read_patiently(session, || session.build(of))?, wanted);
    for attempt in 0..RANKS_ATTEMPTS {
        if all_right(&ranks) {
            break;
        }
        // As the original does each time: if points are missing, the attributes that the build names first get them
        let from_zero = attempt == CLEAR_ATTEMPT;
        let lowest = |needs| if from_zero { 0 } else { needs };
        // Lower ranks first give the points for the others
        for &(attribute, has, needs) in &ranks {
            for _ in lowest(needs)..has {
                try_send(session, Command::DecreaseAttribute { of, attribute })?;
                session.sleep_with_ping(PAUSE)?;
            }
        }
        for &(attribute, has, needs) in &ranks {
            for _ in has.min(lowest(needs))..needs {
                try_send(session, Command::IncreaseAttribute { of, attribute })?;
                session.sleep_with_ping(PAUSE)?;
            }
        }
        comes_true(session, RANKS_LIMIT, || {
            ranks = self::ranks(&session.build(of)?, wanted);
            Ok(all_right(&ranks))
        })?;
    }
    if all_right(&ranks) {
        spend_rest(session, of, wanted.primary.primary_attribute())?;
    }
    let short = ranks.into_iter().filter(|(_, has, needs)| has != needs);
    let short = short.map(|(attribute, has, needs)| {
        let mut names = gw_data::ATTRIBUTES.names(gw_data::AttributeId(attribute.0));
        let name = names.next().unwrap_or("unknown attribute");
        format!("{name} has {has} instead of {needs}")
    });
    Ok(short.collect())
}

fn all_right(ranks: &[(AttributeId, u32, u32)]) -> bool {
    ranks.iter().all(|(_, has, needs)| has == needs)
}

/// The attributes of the build in its order, then the others of both professions. Each with the rank it has and the one it
/// needs.
fn ranks(current: &Build, wanted: &Build) -> Vec<(AttributeId, u32, u32)> {
    let named = wanted.attributes.iter().map(|(attribute, _)| *attribute);
    let professions = std::iter::once(current.primary).chain(current.secondary);
    let others = professions
        .flat_map(Profession::attributes)
        .filter(|attribute| wanted.attributes.iter().all(|(id, _)| id != attribute));
    named
        .chain(others)
        .map(|attribute| (attribute, current.rank(attribute), goal(wanted, attribute)))
        .collect()
}

const REST_LIMIT: Duration = Duration::from_millis(500);
/// Whether points are left cannot be read. After this many commands without an effect there are none.
const REST_ATTEMPTS: u32 = 2;

// GWA2.au3: LoadAttributes
fn spend_rest(session: &Session, of: Member, attribute: AttributeId) -> Result<()> {
    let read = || Ok(session.build(of)?.rank(attribute));
    let mut rank = read_patiently(session, read)?;
    let mut without_effect = 0;
    while rank < Build::MAX_RANK && without_effect < REST_ATTEMPTS {
        try_send(session, Command::IncreaseAttribute { of, attribute })?;
        session.sleep_with_ping(PAUSE)?;
        let before = rank;
        let is_higher = || {
            rank = read()?;
            Ok(rank > before)
        };
        if comes_true(session, REST_LIMIT, is_higher)? {
            without_effect = 0;
        } else {
            without_effect += 1;
        }
    }
    Ok(())
}

const SKILLS_LIMIT: Duration = Duration::from_secs(2);
const SKILLS_ATTEMPTS: u32 = 3;

// GWA2.au3: LoadSkillBar
fn load_skills(session: &Session, of: Member, who: &str, wanted: &Build) -> Result<()> {
    let skills = wanted.skills;
    let mut has: [Option<SkillId>; 8] = read_patiently(session, || session.build(of))?.skills;
    for _ in 0..SKILLS_ATTEMPTS {
        if has == skills {
            return Ok(());
        }
        try_send(session, Command::LoadSkillbar { of, skills })?;
        comes_true(session, SKILLS_LIMIT, || {
            has = session.build(of)?.skills;
            Ok(has == skills)
        })?;
    }
    if has == skills {
        return Ok(());
    }
    let wrong = (1..).zip(has.iter().zip(&skills));
    let wrong: Vec<String> = wrong
        .filter(|(_, (has, needs))| has != needs)
        .map(|(slot, _): (u32, _)| slot.to_string())
        .collect();
    Err(Error::CommandLost(format!(
        "loading the skills of {who}, wrong in slot {}: they may not be unlocked",
        wrong.join(", ")
    )))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::{FakeGame, put};
    use crate::wait::tests::{count, play};
    use gw_core::{Control, Game, HeroId, HeroIndex, MapId, Position};
    use gw_sim::{Character, Map, Scenario, Sim, SimSkill, Value, ms};

    const MORGAHN: HeroId = HeroId(11);
    const LEADERSHIP: AttributeId = AttributeId(40);
    const COMMAND: AttributeId = AttributeId(38);
    const MOTIVATION: AttributeId = AttributeId(39);
    const RESTORATION: AttributeId = AttributeId(33);
    const WIND_PRAYERS: AttributeId = AttributeId(42);

    fn hero(number: u8) -> Member {
        Member::Hero(HeroIndex::new(number).unwrap())
    }

    pub fn skills(first: u32) -> [Option<SkillId>; 8] {
        std::array::from_fn(|slot| Some(SkillId(first + slot as u32)))
    }

    /// Costs 37, 97 and 61 of the 200 points. 5 are left, and rank 9 would cost 11 more than 8.
    fn wanted() -> Build {
        Build {
            primary: Profession::Paragon,
            secondary: Some(Profession::Ritualist),
            attributes: vec![(RESTORATION, 10), (COMMAND, 12), (LEADERSHIP, 8)],
            skills: skills(100),
        }
    }

    /// Paragon and Dervish with other ranks and one skill.
    fn morgahn() -> Character {
        Character::new()
            .professions(Profession::Paragon, Some(Profession::Dervish))
            .attribute(LEADERSHIP, 10)
            .attribute(MOTIVATION, 3)
            .attribute(WIND_PRAYERS, 9)
            .skill(SimSkill::damage(900, 10))
    }

    fn town() -> Map {
        Map::outpost(MapId(55), Position::default())
    }

    fn with(hero: Character) -> Sim {
        let player = Character::new().professions(Profession::Mesmer, None);
        let scenario = Scenario::new(town()).player(player);
        scenario.hero(MORGAHN, hero).start()
    }

    fn is_raise(command: &Command) -> bool {
        matches!(command, Command::IncreaseAttribute { .. })
    }

    fn is_lower(command: &Command) -> bool {
        matches!(command, Command::DecreaseAttribute { .. })
    }

    fn is_bar(command: &Command) -> bool {
        matches!(command, Command::LoadSkillbar { .. })
    }

    fn is_profession(command: &Command) -> bool {
        matches!(command, Command::ChangeSecondProfession { .. })
    }

    fn build_of(sim: &Sim, of: Member) -> Build {
        sim.build(of).unwrap()
    }

    #[test]
    fn a_build_replaces_another() {
        let sim = with(morgahn());
        load_build(&play(&sim), hero(1), &wanted()).unwrap();
        let build = build_of(&sim, hero(1));
        assert!(fits(&build, &wanted()));
        assert_eq!(build.rank(LEADERSHIP), 8);
        assert_eq!(build.rank(MOTIVATION), 0);
        assert_eq!(build.skills, skills(100));
        // Leadership from 10 to 8 and Motivation from 3 to 0. Wind Prayers go with the Dervish
        assert_eq!(count(&sim, is_lower), 2 + 3);
        // Restoration and Command from 0, then two tries for points that are left
        assert_eq!(count(&sim, is_raise), 10 + 12 + 2);
        assert_eq!((count(&sim, is_profession), count(&sim, is_bar)), (1, 1));
    }

    #[test]
    fn a_build_that_is_there_already_is_not_loaded_again() {
        let mut character = Character::new()
            .professions(Profession::Paragon, Some(Profession::Ritualist))
            .attribute(COMMAND, 12)
            .attribute(RESTORATION, 10)
            // One more than needed, from points that were left
            .attribute(LEADERSHIP, 9);
        for id in 100..108 {
            character = character.skill(SimSkill::damage(id, 1));
        }
        let sim = with(character);
        load_build(&play(&sim), hero(1), &wanted()).unwrap();
        assert_eq!(sim.commands(), []);
    }

    #[test]
    fn what_makes_a_build_fit() {
        let other = |change: fn(&mut Build)| {
            let mut build = wanted();
            change(&mut build);
            build
        };
        let has = |change| fits(&other(change), &wanted());
        assert!(has(|_| {}));
        assert!(has(|build| build.attributes[2].1 = 12));
        assert!(has(|build| build.attributes.push((MOTIVATION, 1))));
        assert!(!has(|build| build.attributes[2].1 = 7));
        assert!(!has(|build| build.attributes[0].1 = 11));
        assert!(!has(|build| build.secondary = Some(Profession::Monk)));
        assert!(!has(|build| build.primary = Profession::Monk));
        assert!(!has(|build| build.skills[7] = None));
        // A build without a second profession, and one with a rank that points cannot give
        assert!(fits(&wanted(), &other(|build| build.secondary = None)));
        assert!(fits(&wanted(), &other(|build| build.attributes[1].1 = 15)));
    }

    #[test]
    fn points_that_are_left_go_into_the_primary_attribute() {
        let sim = with(morgahn());
        let build = Build {
            attributes: vec![(COMMAND, 12), (LEADERSHIP, 8)],
            ..wanted()
        };
        load_build(&play(&sim), hero(1), &build).unwrap();
        // 200 - 97 = 103 points, and 12 cost 97
        assert_eq!(build_of(&sim, hero(1)).rank(LEADERSHIP), 12);
    }

    #[test]
    fn missing_points_are_an_error_that_names_the_attribute_but_the_skills_are_loaded() {
        // 61 for Restoration, then 39 are left for Command: 8 cost 37. Leadership gets 1 of the last 2
        let sim = with(morgahn().points(100));
        let error = load_build(&play(&sim), hero(1), &wanted()).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("General Morgahn"), "{text}");
        assert!(text.contains("COMMAND has 8 instead of 12"), "{text}");
        assert!(text.contains("LEADERSHIP has 1 instead of 8"), "{text}");
        assert_eq!(build_of(&sim, hero(1)).skills, skills(100));
    }

    #[test]
    fn a_build_for_another_profession_changes_nothing() {
        let sim = with(morgahn());
        let build = Build {
            primary: Profession::Monk,
            ..wanted()
        };
        let error = load_build(&play(&sim), hero(1), &build).unwrap_err();
        let text = error.to_string();
        for part in ["General Morgahn", "monk", "paragon"] {
            assert!(text.contains(part), "{text}");
        }
        assert_eq!(sim.commands(), []);
    }

    #[test]
    fn a_second_profession_that_never_changes_is_an_error() {
        let sim = with(morgahn());
        sim.world(|world| world.lose_next_of(100, is_profession));
        let error = load_build(&play(&sim), hero(1), &wanted()).unwrap_err();
        assert!(matches!(&error, Error::CommandLost(what) if what.contains("ritualist")));
        assert_eq!(sim.commands().len(), count(&sim, is_profession));
    }

    #[test]
    fn a_build_without_a_second_profession_keeps_the_one_that_is_there() {
        let sim = with(morgahn());
        let build = Build {
            secondary: None,
            attributes: vec![(COMMAND, 12)],
            ..wanted()
        };
        load_build(&play(&sim), hero(1), &build).unwrap();
        let loaded = build_of(&sim, hero(1));
        assert_eq!(count(&sim, is_profession), 0);
        assert_eq!(loaded.secondary, Some(Profession::Dervish));
        assert_eq!(loaded.rank(WIND_PRAYERS), 0);
    }

    #[test]
    fn the_player_gets_a_build_too() {
        let player = Character::new().professions(Profession::Paragon, None);
        let sim = Scenario::new(town()).player(player).start();
        load_build(&play(&sim), Member::Player, &wanted()).unwrap();
        assert!(fits(&build_of(&sim, Member::Player), &wanted()));
    }

    #[test]
    fn lost_commands_are_sent_again() {
        let sim = with(morgahn());
        sim.world(|world| {
            world.lose_next_of(1, is_profession);
            world.lose_next_of(3, is_raise);
            world.lose_next_of(2, is_lower);
            world.lose_next_of(1, is_bar);
        });
        load_build(&play(&sim), hero(1), &wanted()).unwrap();
        let build = build_of(&sim, hero(1));
        assert!(fits(&build, &wanted()));
        assert_eq!((build.rank(LEADERSHIP), build.rank(MOTIVATION)), (8, 0));
        assert_eq!((count(&sim, is_profession), count(&sim, is_bar)), (2, 2));
    }

    #[test]
    fn a_slow_server_does_not_lead_to_wrong_ranks() {
        let sim = with(morgahn());
        sim.world(|world| {
            world.set_ping(ms(400));
            world.delay(Value::Build, ms(300));
        });
        load_build(&play(&sim), hero(1), &wanted()).unwrap();
        sim.sleep(ms(2_000));
        assert!(fits(&build_of(&sim, hero(1)), &wanted()));
        assert_eq!(build_of(&sim, hero(1)).rank(LEADERSHIP), 8);
    }

    #[test]
    fn skills_that_never_come_are_an_error_with_their_slots() {
        let sim = with(morgahn());
        sim.world(|world| world.lose_next_of(100, is_bar));
        let build = Build {
            skills: [900, 101, 0, 0, 0, 0, 0, 108].map(|id| (id != 0).then_some(SkillId(id))),
            ..wanted()
        };
        let error = load_build(&play(&sim), hero(1), &build).unwrap_err();
        assert!(error.to_string().contains("slot 2, 8:"), "{error}");
    }

    #[test]
    fn a_build_that_cannot_be_read_for_a_moment_is_waited_for() {
        let sim = with(morgahn());
        sim.world(|world| {
            world.unreadable(Value::Build, ms(1_500));
            world.after(ms(3_000), |world| world.unreadable(Value::Build, ms(700)));
        });
        load_build(&play(&sim), hero(1), &wanted()).unwrap();
        assert!(fits(&build_of(&sim, hero(1)), &wanted()));
    }

    #[test]
    fn stop_ends_loading_at_once() {
        let sim = with(morgahn());
        let control = Control::new();
        let session = Session::new(&sim, control.clone(), 1, |_| {});
        sim.world(|world| world.after(ms(1_000), move |_| control.stop()));
        let result = load_build(&session, hero(1), &wanted());
        assert_eq!(result, Err(Error::Stopped));
        assert!(sim.now() <= ms(1_100), "{:?}", sim.now());
        assert_eq!(count(&sim, is_bar), 0);
    }

    #[test]
    fn builds_are_not_changed_outside_of_outposts() {
        let field = Map::explorable(MapId(200), Position::default());
        let sim = Scenario::new(field).hero(MORGAHN, morgahn()).start();
        let error = load_build(&play(&sim), hero(1), &wanted()).unwrap_err();
        assert!(error.to_string().contains("outpost"), "{error}");
        assert_eq!(sim.commands(), []);
    }

    // GWA2_ID.au3: every attribute but $ID_ALL_CASTER_PRIMARIES
    #[test]
    fn every_attribute_belongs_to_one_profession() {
        let mut ids: Vec<u32> = Profession::ALL
            .into_iter()
            .flat_map(|profession| {
                let primary = profession.primary_attribute();
                assert!(profession.attributes().any(|id| id == primary));
                profession.attributes().map(|id| id.0)
            })
            .collect();
        ids.sort_unstable();
        let all = gw_data::ATTRIBUTES.iter().map(|(_, id)| id.0);
        let mut all: Vec<u32> = all.filter(|id| *id != 45).collect();
        all.sort_unstable();
        assert_eq!(ids, all);
    }

    // The offsets of GetHeroProfession and GetAttributeByID in GWA2.au3, worked out by hand

    const PROFESSIONS: u32 = 0x30_0000;
    const ATTRIBUTES: u32 = 0x31_0000;

    /// The player with agent 2, and two heroes with agents 3 and 4 that are not on the map.
    fn outpost() -> FakeGame {
        let game = FakeGame::new();
        game.set_heroes(&[(AgentId(3), HeroId(4)), (AgentId(4), MORGAHN)]);
        let mut professions = vec![0; 3 * 0x14];
        let mut attributes = vec![0; 3 * 0x43C];
        let mut bars = vec![0; 3 * 0xBC];
        // In another order than in the party
        for (place, agent) in [4u32, 2, 3].into_iter().enumerate() {
            put(&mut professions, 0x14 * place, agent.to_le_bytes());
            put(&mut attributes, 0x43C * place, agent.to_le_bytes());
            put(&mut bars, 0xBC * place, agent.to_le_bytes());
        }
        // Agent 4: Paragon and Ritualist
        put(&mut professions, 4, 9u32.to_le_bytes());
        put(&mut professions, 8, 8u32.to_le_bytes());
        // Leadership 40 with 8, and 11 with runes. Fast Casting 0 of the player with 5
        put(&mut attributes, 0x14 * 40 + 8, 8u32.to_le_bytes());
        put(&mut attributes, 0x14 * 40 + 0xC, 11u32.to_le_bytes());
        put(&mut attributes, 0x43C + 8, 5u32.to_le_bytes());
        // Skill 100 in slot 2
        put(&mut bars, 36, 100u32.to_le_bytes());
        game.add(PROFESSIONS, &professions);
        game.add(ATTRIBUTES, &attributes);
        game.set_skillbars(&bars);
        game.set(FakeGame::WORLD + 0x6BC, PROFESSIONS);
        game.set(FakeGame::WORLD + 0xAC, ATTRIBUTES);
        let mut player = FakeGame::agent(FakeGame::PLAYER, 0xDB, (0.0, 0.0));
        put(&mut player, 270, [5, 3]);
        game.place(FakeGame::PLAYER, player);
        game
    }

    #[test]
    fn a_hero_without_an_agent_on_the_map_has_a_build() {
        let expected = Build {
            primary: Profession::Paragon,
            secondary: Some(Profession::Ritualist),
            attributes: vec![(LEADERSHIP, 8)],
            skills: [0, 100, 0, 0, 0, 0, 0, 0].map(|id| (id != 0).then_some(SkillId(id))),
        };
        let client = outpost().client();
        assert_eq!(client.build(hero(2)), Ok(expected));
        assert_eq!(client.full_ranks(hero(2)), Ok(vec![(LEADERSHIP, 11)]));
    }

    #[test]
    fn a_hero_without_an_agent_on_the_map_can_be_given_a_build() {
        let game = outpost();
        let of = hero(2);
        let bar = Command::LoadSkillbar {
            of,
            skills: skills(100),
        };
        game.client().send(&bar).unwrap();
        assert_eq!(game.slot(0)[1..5], [0x2C, 0x5D, 4, 8]);
    }

    #[test]
    fn the_professions_of_the_player_are_those_of_its_agent() {
        let build = outpost().client().build(Member::Player).unwrap();
        assert_eq!(build.primary, Profession::Mesmer);
        assert_eq!(build.secondary, Some(Profession::Monk));
        assert_eq!(build.attributes, [(AttributeId(0), 5)]);
    }

    #[test]
    fn a_build_that_is_not_all_there_is_an_error() {
        // The first hero has no profession yet, and there is no third one
        assert!(outpost().client().build(hero(1)).unwrap_err().is_passing());
        assert!(outpost().client().build(hero(3)).unwrap_err().is_passing());
        for (address, value) in [
            (PROFESSIONS, 0),
            (ATTRIBUTES, 0),
            (ATTRIBUTES + 0x14 * 40 + 8, 0xDEAD),
            (FakeGame::WORLD + 0xAC, 0),
        ] {
            let game = outpost();
            game.set(address, value);
            let error = game.client().build(hero(2)).unwrap_err();
            assert!(error.is_passing(), "{address:#x}: {error}");
        }
    }
}
