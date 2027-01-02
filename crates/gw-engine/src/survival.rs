//! Dead players, heroes that can revive, and a wiped party.

use std::time::Duration;

use gw_core::{
    Agent, AgentKind, Allegiance, Command, HeroIndex, Instance, Member, Party, Result, Session,
    SkillId, SkillbarSlot,
};
use gw_data::SKILLS;

use crate::watch::{self, View, Watch};

/// Without signets that work only once.
// Utils-Agents.au3: IsRezSkill
const REVIVING: [&str; 17] = [
    "BY_URALS_HAMMER",
    "JUNUNDU_WAIL",
    "ETERNAL_AURA",
    "WE_SHALL_RETURN",
    "SIGNET_OF_RETURN",
    "DEATH_PACT_SIGNET",
    "FLESH_OF_MY_FLESH",
    "LIVELY_WAS_NAOMEI",
    "RESTORATION",
    "LIGHT_OF_DWAYNA",
    "REBIRTH",
    "RENEW_LIFE",
    "RESTORE_LIFE",
    "RESURRECT",
    "RESURRECTION_CHANT",
    "UNYIELDING_AURA",
    "VENGEANCE",
];

const REVIVING_ONCE: [&str; 2] = ["RESURRECTION_SIGNET", "SUNSPEAR_REBIRTH_SIGNET"];

fn is_reviving(skill: SkillId) -> bool {
    SKILLS.names(skill).any(|name| REVIVING.contains(&name))
}

/// The player is dead, no other player and no henchman of the party is alive in sight, and no living hero has a skill to revive.
// Utils-Agents.au3: IsPlayerAndPartyWiped, which does not look at other players and henchmen
pub fn is_party_wiped(session: &Session) -> Result<bool> {
    is_wiped(session, &View::read(session)?)
}

pub(crate) fn is_wiped(session: &Session, view: &View) -> Result<bool> {
    Ok(view.me.is_dead()
        && !is_another_player_alive(session, view)?
        && !is_a_henchman_alive(session, view)?
        && !can_a_hero_revive(session, view)?)
}

/// The game has given the party up, but the player lives: a mission was lost, or all have resigned.
pub fn is_defeated_alive(session: &Session) -> Result<bool> {
    Ok(session.party()?.defeated && !session.player()?.is_dead())
}

/// Their skills cannot be read. As long as one is alive, the party is not beaten.
fn is_another_player_alive(session: &Session, view: &View) -> Result<bool> {
    if session.map()?.instance != Instance::Explorable {
        return Ok(false);
    }
    let mut others = view.agents.iter();
    Ok(others.any(|agent| is_other_player(agent, &view.me) && !agent.is_dead()))
}

/// Their skills cannot be read either, and nearly all have one to revive.
// https://wiki.guildwars.com/wiki/Henchman
fn is_a_henchman_alive(session: &Session, view: &View) -> Result<bool> {
    let party = session.party()?;
    let is_one = |agent: &Agent| party.henchmen.iter().any(|it| it.agent == agent.id);
    let mut henchmen = view.agents.iter().filter(|it| is_one(it));
    Ok(henchmen.any(|it| !it.is_dead()))
}

/// Only right in explorable areas: in outposts, the game shows all players as one party.
// Follower.au3: FollowerResolveLeaderID, Utils-Agents.au3: GetParty
pub(crate) fn is_other_player(agent: &Agent, me: &Agent) -> bool {
    agent.kind == AgentKind::Living
        && agent.allegiance == Allegiance::Team
        && agent.type_map & Agent::TYPE_PARTY != 0
        && agent.login_number > 0
        && agent.login_number != me.login_number
}

// Utils-Agents.au3: HasRezMemberAlive and FindHeroesWithRez
fn can_a_hero_revive(session: &Session, view: &View) -> Result<bool> {
    let party = session.party()?;
    for (index, hero) in hero_places(&party).zip(&party.heroes) {
        let is_able = view
            .agents
            .iter()
            .any(|agent| Some(agent.id) == hero.agent && agent.is_mine() && !agent.is_dead());
        if !is_able {
            continue;
        }
        let bar = session.skillbar(Member::Hero(index))?;
        if bar.slots.iter().filter_map(|s| s.skill).any(is_reviving) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Somebody else in the party is alive and has a skill to revive. Unlike above, signets that work only once count too, as long as
/// they are charged. The skills of henchmen and other players cannot be read, so they are taken to have one.
pub(crate) fn can_hero_or_henchman_revive(session: &Session, view: &View) -> Result<bool> {
    let party = session.party()?;
    if !party.henchmen.is_empty() || is_another_player_alive(session, view)? {
        return Ok(true);
    }
    for (index, hero) in hero_places(&party).zip(&party.heroes) {
        let is_able = view
            .agents
            .iter()
            .any(|agent| Some(agent.id) == hero.agent && agent.is_mine() && !agent.is_dead());
        if !is_able {
            continue;
        }
        let bar = session.skillbar(Member::Hero(index))?;
        let can_revive = |slot: &SkillbarSlot| {
            slot.skill.is_some_and(|skill| {
                is_reviving(skill)
                    || slot.recharged
                        && SKILLS
                            .names(skill)
                            .any(|name| REVIVING_ONCE.contains(&name))
            })
        };
        if bar.slots.iter().any(can_revive) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn hero_places(party: &Party) -> impl Iterator<Item = HeroIndex> {
    (1..=7).filter_map(HeroIndex::new).take(party.heroes.len())
}

/// Takes back the flags of all heroes.
// GWA2.au3: CancelAllHeroes
pub(crate) fn call_heroes_back(watch: &Watch) -> watch::Result<()> {
    let party = watch.read(|| watch.session.party())?;
    for hero in hero_places(&party) {
        watch.send(Command::FlagHero { hero, at: None })?;
    }
    Ok(())
}

/// Counts how often the party was wiped in a run. Ask it between the steps of a run, and while waiting.
///
/// As in the original, a party that stays wiped counts again every 10 seconds. How often it is asked makes no difference.
// Utils-Agents.au3: TrackPartyStatus and IsRunFailed
#[derive(Debug, Default)]
pub struct WipeTracker {
    wipes: u32,
    looked_at: Option<Duration>,
}

impl WipeTracker {
    // LuxonMountQinkai.au3: AdlibRegister('TrackPartyStatus', 10000)
    const INTERVAL: Duration = Duration::from_secs(10);
    // Utils-Agents.au3: IsRunFailed, maxPartyWipesCount
    const ALLOWED: u32 = 5;

    pub fn new() -> Self {
        Self::default()
    }

    /// Looks at the party, and says whether it was wiped too often.
    ///
    /// Without a player, as while a map loads, nothing is counted.
    pub fn is_run_failed(&mut self, session: &Session) -> Result<bool> {
        let now = session.now();
        let is_due = self
            .looked_at
            .is_none_or(|at| now.saturating_sub(at) >= Self::INTERVAL);
        if is_due {
            match is_party_wiped(session) {
                Ok(is_wiped) => {
                    self.looked_at = Some(now);
                    if is_wiped {
                        self.wipes += 1;
                        session.info(format!("The party was wiped, count {}", self.wipes));
                    }
                }
                Err(error) if error.is_passing() => {}
                Err(error) => return Err(error),
            }
        }
        Ok(self.wipes > Self::ALLOWED)
    }

    pub fn wipes(&self) -> u32 {
        self.wipes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reviving_skill_has_an_id() {
        for name in REVIVING.iter().chain(&REVIVING_ONCE) {
            assert!(SKILLS.id(name).is_some(), "{name}");
        }
    }
}
