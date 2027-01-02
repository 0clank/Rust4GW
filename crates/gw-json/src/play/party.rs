//! Who plays: the character, its build, its heroes and its title, before a run begins.

use std::sync::Arc;

use gw_api::builds::{fits, load_build};
use gw_api::henchmen::hire;
use gw_api::orders::{change_weapon_set, show_title};
use gw_api::teams::{
    HeroPlan, Place, add_hero, check_party_size, party_limit, set_up_heroes, set_up_party,
};
use gw_core::{Build, Error, HeroId, HeroIndex, Member, Profession, Result, Session, WeaponSet};
use gw_engine::gather;

use super::{READ_LIMIT, read};
use crate::campaign::own_heroes;
use crate::classes::Classes;
use crate::format::{Bot, HeroSetup, PartySetup, Player, Team};
use crate::teams::Teams;

/// Which henchmen are wanted, the most important first. In a small party a healer and damage from afar help the most, and somebody has to
/// stand in front of a character that fights from afar. Next to `heroes`, who do harm themselves, a second healer helps more.
// https://wiki.guildwars.com/wiki/Henchman tells only who there is
fn wanted_henchmen(of: Option<Profession>, heroes: usize) -> [Profession; 7] {
    use Profession::{Assassin, Dervish, Warrior};
    use Profession::{Elementalist, Mesmer, Monk, Necromancer, Ritualist};
    match of {
        _ if heroes >= MANY_HEROES => [
            Monk,
            Ritualist,
            Monk,
            Elementalist,
            Necromancer,
            Mesmer,
            Warrior,
        ],
        Some(Warrior | Assassin | Dervish) => [
            Monk,
            Ritualist,
            Elementalist,
            Monk,
            Necromancer,
            Mesmer,
            Warrior,
        ],
        _ => [
            Monk,
            Ritualist,
            Warrior,
            Elementalist,
            Monk,
            Necromancer,
            Mesmer,
        ],
    }
}

const MANY_HEROES: usize = 4;

/// The heroes of Eye of the North, in the order in which they get a place. Ogden, Gwen and Vekk join any character that has been to
/// the Hall of Monuments, and M.O.X. one that meets him outside of a port. The story brings the others, but for Xandra, who wants
/// to be beaten in the Norn Fighting Tournament. Livia's minions and Xandra's spirits help the most.
// https://wiki.guildwars.com/wiki/Hero
const HEROES_OF_THE_NORTH: [&str; 8] = [
    "OGDEN",
    "GWEN",
    "VEKK",
    "LIVIA",
    "XANDRA",
    "PYRE_FIERCESHOT",
    "MOX",
    "JORA",
];

/// What a bot file and the user say about the party.
#[derive(Clone, Debug, Default)]
pub(crate) struct PartyPlan {
    player: Vec<Player>,
    party: PartySetup,
    title: Option<gw_data::TitleId>,
    teams: Teams,
    /// Characters on other clients. If there are any, they are the party.
    followers: Vec<String>,
    /// Henchmen fill up the team of the user.
    henchmen: bool,
    /// For a character that grows up in a campaign.
    classes: Option<Arc<Classes>>,
}

/// Where the heroes really are that a bot names by their place in its file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// One for each hero of the bot, `None` if it did not join. Without a list the bot means the party as it is.
    of_bot: Option<Vec<Option<HeroIndex>>>,
}

impl Places {
    /// `None` if this hero is not there.
    pub fn find(&self, session: &Session, named: HeroIndex) -> Result<Option<HeroIndex>> {
        let real = match &self.of_bot {
            Some(places) => places.get(named.index()).copied().flatten(),
            None => Some(named),
        };
        let party = read(session, "reading the party", READ_LIMIT, || session.party())?;
        Ok(real.filter(|hero| party.hero(*hero).is_some()))
    }
}

impl PartyPlan {
    /// For what is played with the user's own team and any character.
    pub fn of_user(teams: Teams) -> Self {
        Self {
            teams,
            ..Self::default()
        }
    }

    /// The same with heroes who have to come along.
    pub fn with_needed(mut self, heroes: &[&'static gw_data::Hero]) -> Self {
        self.party.needs = heroes.to_vec();
        self
    }

    pub fn new(bot: &Bot, teams: Teams) -> Self {
        Self {
            player: bot.player.clone(),
            party: bot.party.clone(),
            title: bot.title,
            teams,
            followers: Vec::new(),
            henchmen: false,
            classes: None,
        }
    }

    /// In place of the team of the bot. Its places are then those in the party, as in the original.
    // BotsHub.au3: GeneralFarmSetup, and IsTeamAutoSetup in the bots, which then leave the party alone
    pub fn with_team_of_user(mut self, is_wanted: bool) -> Self {
        if is_wanted {
            self.party.team = Team::User;
        }
        self
    }

    pub fn with_followers(self, followers: Vec<String>) -> Self {
        Self { followers, ..self }
    }

    pub fn with_henchmen(self, henchmen: bool) -> Self {
        Self { henchmen, ..self }
    }

    pub fn with_classes(self, classes: Option<Arc<Classes>>) -> Self {
        Self { classes, ..self }
    }

    pub fn is_of_campaign(&self) -> bool {
        self.classes.is_some()
    }

    pub fn classes(&self) -> Option<Arc<Classes>> {
        self.classes.clone()
    }

    /// Fails if the bot is not for the profession of the character.
    pub fn check_character(&self, session: &Session) -> Result<()> {
        self.character(session).map(|_| ())
    }

    /// The entry of the file for the character. `None` if any will do.
    fn character(&self, session: &Session) -> Result<Option<&Player>> {
        if self.player.is_empty() {
            return Ok(None);
        }
        let is = profession(session)?;
        let named = self.player.iter().find(|one| one.profession == Some(is));
        let any = || self.player.iter().find(|one| one.profession.is_none());
        named.or_else(any).map(Some).ok_or_else(|| {
            let wanted = self.player.iter().filter_map(|one| one.profession);
            let wanted: Vec<_> = wanted.map(Profession::name).collect();
            Error::Refused(format!(
                "this bot does not support the profession of the character, {}. It supports: {}",
                is.name(),
                wanted.join(", ")
            ))
        })
    }

    /// Everything that can only be done in an outpost. The player has to be in the one where the bot starts.
    ///
    /// What the file needs is an error if it is missing. What only comes from the user's own team is a warning, as in the
    /// original.
    // Utils-Party.au3: EnsureTeamForCurrentMap
    pub fn set_up(&self, session: &Session) -> Result<Places> {
        let character = self.character(session)?;
        let has_followers = !self.followers.is_empty();
        let places = match self.party.team {
            _ if has_followers => self.bring_followers(session, character)?,
            Team::Keep => Places::default(),
            Team::None => {
                set_up_heroes(session, &[])?;
                Places::default()
            }
            Team::Bot => self.bring_own_heroes(session)?,
            Team::User => {
                let has_build = character.is_some_and(|player| player.build.is_some());
                let makes_build = self.makes_build().is_some();
                self.bring_team_of_user(session, !has_build && !makes_build)?;
                Places::default()
            }
        };
        for hero in &self.party.needs {
            // It is there already, except with followers or without a team of the user
            if !add_hero(session, hero.id)? {
                return Err(Error::Refused(format!(
                    "the game only lets a party in here with {}, who did not join",
                    hero.display_name
                )));
            }
        }
        if let Some(size) = self.party.size {
            check_party_size(session, usize::from(size))?;
        }
        match character.and_then(|player| player.build.as_ref()) {
            Some(build) => load_build(session, Member::Player, &(&build.template).into())?,
            None => self.load_own_build(session)?,
        }
        self.dress(session, character)?;
        Ok(places)
    }

    fn makes_build(&self) -> Option<&Classes> {
        self.classes.as_deref().filter(|it| it.makes_builds)
    }

    /// For a character that grows up in a campaign: the build of the user's team, if it has learned all its skills, or else what is
    /// planned for its profession. Does nothing for others.
    pub fn load_own_build(&self, session: &Session) -> Result<()> {
        match self.grown_build(session)? {
            Some(build) => load_if_possible(session, &build),
            None => Ok(()),
        }
    }

    fn grown_build(&self, session: &Session) -> Result<Option<Build>> {
        let Some(classes) = self.makes_build() else {
            return Ok(None);
        };
        let player = read(session, "reading the level", READ_LIMIT, || {
            session.player()
        })?;
        let current = read(session, "reading the build", READ_LIMIT, || {
            session.build(Member::Player)
        })?;
        let book = match read(session, "reading the learned skills", READ_LIMIT, || {
            session.skill_book()
        }) {
            Ok(book) => book,
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(error) => {
                session.warn(format!("The build stays as it is: {error}"));
                return Ok(None);
            }
        };
        let limit = party_limit(session)? as usize;
        let of_user = self.teams.for_party(limit);
        let of_user = of_user.and_then(|team| team.player().ok().flatten());
        let can_play = |build: &Build| {
            build.primary == current.primary
                && build
                    .skills
                    .iter()
                    .flatten()
                    .all(|skill| book.knows(*skill))
        };
        let planned = || classes.build(current.primary, current.secondary, player.level, &book);
        Ok(of_user.filter(can_play).or_else(planned))
    }

    /// Weapons and title, which can be changed anywhere.
    fn dress(&self, session: &Session, character: Option<&Player>) -> Result<()> {
        if let Some(set) = character.and_then(|player| WeaponSet::new(player.weapon_set?)) {
            change_weapon_set(session, set)?;
        }
        if let Some(title) = self.title {
            show_title(session, Some(gw_core::TitleId(title.0)))?;
        }
        Ok(())
    }

    /// The same in the middle of a run, outside of an outpost. `None` if something is not as the bot needs it and could only
    /// be changed in an outpost.
    pub fn take_over(&self, session: &Session) -> Result<Option<Places>> {
        let character = self.character(session)?;
        if let Some(build) = character.and_then(|player| player.build.as_ref()) {
            let look = || session.build(Member::Player);
            let current = read(session, "reading the build", READ_LIMIT, look)?;
            if !fits(&current, &(&build.template).into()) {
                return Ok(None);
            }
        }
        let party = read(session, "reading the party", READ_LIMIT, || session.party())?;
        let is_size = |size| party.size() == usize::from(size);
        if !self.party.size.is_none_or(is_size) {
            return Ok(None);
        }
        let mut places = Places::default();
        if self.party.team == Team::Bot {
            let mut there: Vec<Option<HeroId>> =
                party.heroes.iter().map(|hero| Some(hero.hero)).collect();
            let found = self.own_heroes(session)?.into_iter().map(|wanted| {
                let place = there
                    .iter()
                    .position(|hero| hero.is_some_and(|hero| is_meant(wanted, hero)))?;
                there[place] = None;
                HeroIndex::new(u8::try_from(place + 1).ok()?)
            });
            let found: Vec<_> = found.collect();
            if self.party.required && found.contains(&None) {
                return Ok(None);
            }
            places.of_bot = Some(found);
        }
        self.dress(session, character)?;
        Ok(Some(places))
    }

    /// The heroes of the file that come along with this character.
    fn own_heroes(&self, session: &Session) -> Result<Vec<&HeroSetup>> {
        let heroes = &self.party.heroes;
        if heroes.iter().all(|hero| hero.with.is_none()) {
            return Ok(heroes.iter().collect());
        }
        let is = profession(session)?;
        let comes = |hero: &&HeroSetup| hero.with.is_none_or(|with| with == is);
        Ok(heroes.iter().filter(comes).collect())
    }

    fn bring_own_heroes(&self, session: &Session) -> Result<Places> {
        let heroes = self.own_heroes(session)?;
        let plans: Vec<HeroPlan> = heroes.into_iter().map(HeroPlan::from).collect();
        let team = set_up_heroes(session, &plans)?;
        if self.party.required && !team.is_complete() {
            let mut reasons: Vec<_> = team.problems.iter().map(Error::to_string).collect();
            if team.places.contains(&Place::NoRoom) {
                reasons.push("the party has no room for all of them".into());
            }
            return Err(Error::Failed(format!(
                "this bot only works with its own heroes: {}",
                reasons.join("; ")
            )));
        }
        let places = team.places.into_iter().map(|place| match place {
            Place::Taken { index, .. } => Some(index),
            Place::NotJoined | Place::NoRoom => None,
        });
        Ok(Places {
            of_bot: Some(places.collect()),
        })
    }

    /// The heroes that are in the party stay, as long as there is room for them.
    fn bring_followers(&self, session: &Session, character: Option<&Player>) -> Result<Places> {
        let mut places = Places::default();
        match self.party.team {
            Team::Bot if self.party.required => {
                return Err(Error::Refused(
                    "this bot only works with its own heroes, and not with other players".into(),
                ));
            }
            Team::Bot => {
                session.warn("The heroes of this bot stay at home: your other clients come along");
                // What the bot wants of its heroes is left out
                places.of_bot = Some(Vec::new());
            }
            Team::User if character.is_none_or(|player| player.build.is_none()) => {
                let limit = party_limit(session)? as usize;
                self.load_build_of_user(session, limit)?;
            }
            Team::User | Team::Keep | Team::None => {}
        }
        gather(session, &self.followers)?;
        Ok(places)
    }

    /// Cuts the team down to the room there is. The heroes without whom the game lets nobody in stay, or take the last places.
    fn make_room_for_needed(&self, plans: &mut Vec<HeroPlan>, room: usize) {
        let is_needed = |plan: &HeroPlan| {
            let first = plan.heroes.first();
            self.party.needs.iter().any(|hero| first == Some(&hero.id))
        };
        for hero in &self.party.needs {
            if !plans
                .iter()
                .any(|plan| plan.heroes.first() == Some(&hero.id))
            {
                plans.push(HeroPlan::new(hero.id));
            }
        }
        while plans.len() > room {
            let last = plans.iter().rposition(|plan| !is_needed(plan));
            plans.remove(last.unwrap_or(plans.len() - 1));
        }
    }

    /// The build that the user's team for a party of this size has for the player.
    fn load_build_of_user(&self, session: &Session, limit: usize) -> Result<()> {
        let Some(team) = self.teams.for_party(limit) else {
            return Ok(());
        };
        let build = team.player().unwrap_or_else(|problem| {
            session.warn(format!("Your team for {}: {problem}", team.size()));
            None
        });
        match build {
            Some(build) => load_if_possible(session, &build),
            None => Ok(()),
        }
    }

    // Utils-Party.au3: EnsureTeamForCurrentMap, SetupPlayerOfTeam
    fn bring_team_of_user(&self, session: &Session, with_build: bool) -> Result<()> {
        let mut limit = party_limit(session)? as usize;
        if let Some(size) = self.party.size {
            limit = limit.min(usize::from(size));
        }
        let team = self.teams.for_party(limit);
        if team.is_none() && !self.henchmen {
            session.warn("You have no team of your own yet: the party stays as it is");
            return Ok(());
        }
        if with_build {
            self.load_build_of_user(session, limit)?;
        }
        let mut plans = Vec::new();
        if let Some(team) = team {
            let (of_team, problems) = team.plans();
            for problem in problems {
                session.warn(format!("Your team for {}: {problem}", team.size()));
            }
            plans = of_team;
        }
        if let Some(classes) = &self.classes {
            change_heroes(&mut plans, classes, own_heroes(session)?.as_deref());
        }
        // Without a plan, those who are there stay
        let heroes = plans.len().max(session.party()?.heroes.len());
        let henchmen = wanted_henchmen(session.player()?.primary, heroes);
        if team.is_none() && plans.is_empty() && self.party.needs.is_empty() {
            return hire(session, limit, &henchmen).map(|_| ());
        }
        self.make_room_for_needed(&mut plans, limit.saturating_sub(1));
        // What is missing was said already
        match self.henchmen {
            true => set_up_party(session, &plans, limit, &henchmen).map(|_| ()),
            false => set_up_heroes(session, &plans).map(|_| ()),
        }
    }
}

/// The heroes that a character of a campaign takes along, of those in the user's team and those that it gets on the way. Without
/// a list of its `own` ones, each is tried.
fn change_heroes(plans: &mut Vec<HeroPlan>, classes: &Classes, own: Option<&[HeroId]>) {
    let is_mercenary =
        |hero: &HeroId| gw_data::heroes::by_id(*hero).is_some_and(gw_data::Hero::is_mercenary);
    if !classes.mercenaries {
        plans.retain_mut(|plan| {
            plan.heroes.retain(|hero| !is_mercenary(hero));
            !plan.heroes.is_empty()
        });
    }
    let Some(own) = own else {
        return;
    };
    // The game takes seconds for each that does not come
    plans.retain(|plan| plan.heroes.iter().any(|hero| own.contains(hero)));
    if classes.quick_heroes {
        let quick = HEROES_OF_THE_NORTH.iter().filter_map(|name| {
            let hero = gw_data::heroes::by_name(name)?.id;
            let is_planned = plans.iter().any(|plan| plan.heroes.contains(&hero));
            (own.contains(&hero) && !is_planned).then(|| HeroPlan {
                build: classes.build_of_hero(hero).cloned(),
                build_is_optional: true,
                ..HeroPlan::new(hero)
            })
        });
        let quick: Vec<_> = quick.collect();
        plans.extend(quick);
    }
}

/// The build of the user's team is no need of the bot.
fn load_if_possible(session: &Session, build: &Build) -> Result<()> {
    match load_build(session, Member::Player, build) {
        Err(error @ (Error::Failed(_) | Error::CommandLost(_))) => {
            session.warn(error.to_string());
            Ok(())
        }
        result => result,
    }
}

fn is_meant(wanted: &HeroSetup, hero: HeroId) -> bool {
    wanted.heroes.iter().any(|named| named.id == hero)
        || wanted.profession.is_some()
            && gw_data::heroes::by_id(hero).is_some_and(|hero| hero.profession == wanted.profession)
}

fn profession(session: &Session) -> Result<Profession> {
    read(session, "reading the profession", READ_LIMIT, || {
        let player = session.player()?;
        player
            .primary
            .ok_or_else(|| Error::Unreadable("the profession of the character".into()))
    })
}
