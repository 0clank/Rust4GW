//! Single orders to the player and the heroes: titles, weapon sets, flags, skills of heroes.
//!
//! Of titles, weapon sets and flags, the game does not let us read whether they took effect, so a lost command goes unnoticed.

use std::time::Duration;

use gw_core::{
    AgentId, Command, Error, HeroIndex, Member, Position, Result, Session, SkillSlot, TitleId,
    WeaponSet,
};

use crate::builds::{comes_true, name};
use crate::wait::{read_patiently, try_send};

const ATTEMPTS: u32 = 3;
// CampaignStory.au3: CampaignStoryFlag
const PAUSE: Duration = Duration::from_millis(150);

/// Hands a command to the game that shows no effect.
fn send(session: &Session, command: &Command, what: &str) -> Result<()> {
    for _ in 0..ATTEMPTS {
        let sent = try_send(session, command.clone())?;
        session.sleep_with_ping(PAUSE)?;
        if sent {
            return Ok(());
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

/// Shows a title of the character, or none.
// GWA2.au3: SetDisplayedTitle
pub fn show_title(session: &Session, title: Option<TitleId>) -> Result<()> {
    send(session, &Command::ShowTitle(title), "showing the title")
}

// GWA2.au3: ChangeWeaponSet
pub fn change_weapon_set(session: &Session, set: WeaponSet) -> Result<()> {
    let what = format!("changing to weapon set {}", set.number());
    send(session, &Command::ChangeWeaponSet(set), &what)
}

/// Sends all heroes to a point.
// GWA2.au3: CommandAll
pub fn flag_party(session: &Session, at: Position) -> Result<()> {
    send(session, &Command::FlagParty(Some(at)), "flagging the party")
}

/// Sends a hero to a point, or calls it back.
// GWA2.au3: CommandHero and CancelHero
pub fn flag_hero(session: &Session, hero: HeroIndex, at: Option<Position>) -> Result<()> {
    let what = format!("the flag of hero {}", hero.number());
    send(session, &Command::FlagHero { hero, at }, &what)
}

/// Calls all heroes back, also those with a flag of their own.
// CampaignStory.au3: CampaignStoryAction, `unflag`
pub fn call_all_back(session: &Session) -> Result<()> {
    let what = "calling the heroes back";
    send(session, &Command::FlagParty(None), what)?;
    let count = read_patiently(session, || session.party())?.heroes.len();
    for hero in (1..=7).filter_map(HeroIndex::new).take(count) {
        flag_hero(session, hero, None)?;
    }
    Ok(())
}

/// Longest time until a hero begins with a skill.
const BEGIN_LIMIT: Duration = Duration::from_secs(2);

/// Makes a hero use a skill once. `None` as the target is the hero itself. Returns when the hero has begun with it.
// GWA2.au3: UseHeroSkill, which does not look whether the hero did it
pub fn use_hero_skill(
    session: &Session,
    hero: HeroIndex,
    slot: SkillSlot,
    target: Option<AgentId>,
) -> Result<()> {
    let of = Member::Hero(hero);
    let who = name(session, of)?;
    let number = slot.number();
    let bar = read_patiently(session, || session.skillbar(of))?;
    let state = *bar.slot(slot);
    let Some(skill) = state.skill else {
        return Err(Error::Failed(format!("{who} has no skill {number}")));
    };
    if !state.recharged {
        return Err(Error::Failed(format!(
            "skill {number} of {who} is not recharged yet"
        )));
    }
    let has_begun = || {
        if !session.skillbar(of)?.slot(slot).recharged {
            return Ok(true);
        }
        let party = session.party()?;
        let Some(agent) = party.hero(hero).and_then(|hero| hero.agent) else {
            return Ok(false);
        };
        let agent = session.agent(agent)?;
        Ok(agent.is_some_and(|agent| agent.skill == Some(skill)))
    };
    for _ in 0..ATTEMPTS {
        try_send(session, Command::UseHeroSkill { hero, slot, target })?;
        if comes_true(session, BEGIN_LIMIT, has_begun)? {
            return Ok(());
        }
    }
    Err(Error::CommandLost(format!(
        "skill {number} of {who}: the target may be too far away, or the energy missing"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{HeroId, MapId};
    use gw_sim::{Character, Happened, Map, Scenario, Sim, SimSkill, ms};

    const HEAL: u32 = 100;

    fn hero(number: u8) -> HeroIndex {
        HeroIndex::new(number).unwrap()
    }

    fn slot(number: u8) -> SkillSlot {
        SkillSlot::new(number).unwrap()
    }

    /// Two heroes. The first has a skill that it does not use by itself, because nobody is hurt.
    fn field() -> Sim {
        let healer = Character::new().skill(SimSkill::heal(HEAL, 50));
        Scenario::new(Map::explorable(MapId(200), Position::default()))
            .hero(HeroId(3), healer)
            .hero(HeroId(4), Character::new())
            .start()
    }

    fn uses(sim: &Sim) -> Vec<AgentId> {
        let log = sim.log().into_iter();
        log.filter_map(|entry| match entry.what {
            Happened::SkillUsed { target, .. } => Some(target),
            _ => None,
        })
        .collect()
    }

    #[test]
    fn a_hero_uses_a_skill_once_although_the_command_is_lost_once() {
        let sim = field();
        sim.world(|world| world.lose_next(1));
        let me = play(&sim).player_id().unwrap();
        use_hero_skill(&play(&sim), hero(1), slot(1), Some(me)).unwrap();
        play(&sim).sleep(ms(10_000)).unwrap();
        assert_eq!(uses(&sim), [me]);
    }

    #[test]
    fn a_skill_of_a_hero_that_cannot_be_used_is_an_error() {
        let sim = field();
        let use_skill = |number, place| {
            let used = use_hero_skill(&play(&sim), hero(number), slot(place), None);
            used.unwrap_err().to_string()
        };
        assert!(use_skill(1, 2).contains("has no skill 2"));
        assert!(use_skill(3, 1).contains("no hero 3"));
        use_hero_skill(&play(&sim), hero(1), slot(1), None).unwrap();
        play(&sim).sleep(ms(1_500)).unwrap();
        assert!(use_skill(1, 1).contains("not recharged"));

        let sim = field();
        let gone = |command: &Command| matches!(command, Command::UseHeroSkill { .. });
        sim.world(|world| world.lose_next_of(u32::MAX, gone));
        let error = use_hero_skill(&play(&sim), hero(1), slot(1), None).unwrap_err();
        assert!(matches!(error, Error::CommandLost(_)), "{error}");
        assert_eq!(count(&sim, gone), 3);
    }

    #[test]
    fn flagged_heroes_stay_away_until_they_are_called_back() {
        let sim = field();
        let session = play(&sim);
        let places = || {
            session.sleep(ms(15_000)).unwrap();
            let heroes = sim.world(|world| world.heroes());
            heroes.into_iter().map(|hero| hero.position.x as i32)
        };
        flag_party(&session, Position::new(2_000.0, 0.0)).unwrap();
        flag_hero(&session, hero(2), Some(Position::new(-2_000.0, 0.0))).unwrap();
        assert_eq!(places().collect::<Vec<_>>(), [2_000, -2_000]);
        call_all_back(&session).unwrap();
        assert!(places().all(|x| x.abs() < 300));
    }
}
