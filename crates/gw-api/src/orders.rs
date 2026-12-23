//! Single orders to the player and the heroes: status, titles, weapon sets, flags, skills of heroes, ending enchantments.
//!
//! Of the status, titles, weapon sets and flags, the game does not let us read whether they took effect, so a lost command goes unnoticed.

use std::time::Duration;

use gw_core::{
    AgentId, Command, Error, HeroIndex, Member, OnlineStatus, Position, Result, Session, SkillId,
    SkillSlot, TitleId, WeaponSet,
};

use crate::builds::{comes_true, name};
use crate::inventory::send_until;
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

/// Whether friends see the player as online. Counts until somebody changes it, or the player logs in again.
// GWA2.au3: SetPlayerStatus
pub fn set_status(session: &Session, status: OnlineStatus) -> Result<()> {
    let what = "changing the status that friends see";
    send(session, &Command::SetStatus(status), what)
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

/// Ends an enchantment that the player maintains. `None` as the target is the player. False if there is none on this target.
///
/// Checks that it is gone, and sends the command again if not.
// GWA2.au3: DropBuff, which does not look whether it worked
pub fn drop_enchantment(
    session: &Session,
    skill: SkillId,
    target: Option<AgentId>,
) -> Result<bool> {
    let target = match target {
        Some(target) => target,
        None => read_patiently(session, || session.player_id())?,
    };
    let kept = || session.maintained(Member::Player);
    let kept_now = read_patiently(session, kept)?;
    let Some(wanted) = kept_now
        .iter()
        .find(|one| one.skill == skill && one.target == target)
    else {
        return Ok(false);
    };
    let what = match gw_data::SKILLS.names(skill).next() {
        Some(name) => format!("ending the enchantment {name}"),
        None => format!("ending the enchantment {skill}"),
    };
    send_until(session, &what, &Command::DropBuff(wanted.id), || {
        Ok(!kept()?.iter().any(|one| one.id == wanted.id))
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{HeroId, MapId};
    use gw_sim::{Character, Effect, Happened, Map, Scenario, Sim, SimSkill, ms};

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

    fn drops(command: &Command) -> bool {
        matches!(command, Command::DropBuff(_))
    }

    /// The player keeps up skill 242 on itself and on the first hero. Returns the hero's agent.
    fn enchanted() -> (Sim, AgentId) {
        let bond = SimSkill::new(242, Effect::Nothing)
            .recharge(ms(0))
            .maintained();
        let sim = Scenario::new(Map::explorable(MapId(200), Position::default()))
            .player(Character::new().skill(bond))
            .hero(HeroId(3), Character::new())
            .start();
        let other = sim.world(|world| world.heroes())[0].id;
        for target in [None, Some(other)] {
            let slot = slot(1);
            let session = play(&sim);
            session.send(Command::UseSkill { slot, target }).unwrap();
            session.sleep(ms(3_000)).unwrap();
        }
        (sim, other)
    }

    #[test]
    fn ends_the_enchantment_on_the_right_target_although_the_command_is_lost_once() {
        let (sim, other) = enchanted();
        let session = play(&sim);
        sim.world(|world| world.lose_next_of(1, drops));
        let bond = SkillId(242);
        assert_eq!(drop_enchantment(&session, bond, Some(other)), Ok(true));
        let kept = session.maintained(Member::Player).unwrap();
        let targets: Vec<_> = kept.iter().map(|one| one.target).collect();
        assert_eq!(targets, [session.player_id().unwrap()]);
        assert_eq!(count(&sim, drops), 2);

        // There is none on it any more, nor of another skill
        assert_eq!(drop_enchantment(&session, bond, Some(other)), Ok(false));
        assert_eq!(drop_enchantment(&session, SkillId(1), None), Ok(false));
        assert_eq!(count(&sim, drops), 2);
        assert_eq!(drop_enchantment(&session, bond, None), Ok(true));
    }

    #[test]
    fn an_enchantment_that_stays_is_a_lost_command() {
        let (sim, _) = enchanted();
        sim.world(|world| world.lose_next_of(u32::MAX, drops));
        let error = drop_enchantment(&play(&sim), SkillId(242), None).unwrap_err();
        assert!(matches!(error, Error::CommandLost(_)), "{error}");
        assert_eq!(count(&sim, drops), 3);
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
