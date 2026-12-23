//! Getting ready again in another town, in the middle of a run.

use std::cell::{Cell, RefCell};

use gw_api::teams::{add_hero, party_limit};
use gw_core::{Difficulty, HeroId, Instance, Result, Session};
use gw_engine::cinematics::wait_loaded;
use gw_json::format::{Mode, Team};
use gw_json::{Bot, Choices, Setup};

use super::{Play, read};

/// What is known for it from the beginning of the run.
pub struct Town {
    bot: Bot,
    choices: Choices,
    /// Those that were in the party when the run began, without the ones that could not be added again.
    heroes: RefCell<Vec<HeroId>>,
    /// The mode that was set here last. The consumables depend on it.
    mode: Cell<Option<Difficulty>>,
}

impl Town {
    pub fn new(bot: &Bot, choices: &Choices) -> Self {
        let mut bot = bot.clone();
        if matches!(bot.party.team, Team::Keep | Team::User) {
            // Some team fits every size if there is one at all
            let has_team = choices.teams.for_party(8).is_some();
            bot.party.team = if has_team { Team::User } else { Team::Keep };
        }
        Self {
            bot,
            choices: choices.clone(),
            heroes: RefCell::default(),
            mode: Cell::default(),
        }
    }

    // TitleTour.au3: TitleTourFarm
    pub fn note_heroes(&self, session: &Session) -> Result<()> {
        if self.bot.party.team == Team::Keep {
            let party = read(session, |session| session.party())?;
            let heroes = party.heroes.iter().map(|hero| hero.hero);
            self.heroes.replace(heroes.collect());
        }
        Ok(())
    }

    /// See `gw.travel.prepare_town`.
    // TitleTour.au3: TitleTourRun, TitleTourPrepareTown
    pub fn prepare(
        &self,
        play: &Play,
        hard_mode: Option<bool>,
        free_slots: Option<u32>,
    ) -> Result<()> {
        let session = &play.session;
        let mut bot = self.bot.clone();
        bot.mode = match hard_mode {
            Some(true) => Mode::Hard,
            Some(false) => Mode::Normal,
            None => bot.mode,
        };
        bot.free_slots = free_slots.unwrap_or(bot.free_slots);
        // Without an outpost to go to, the bags would not be cleared
        bot.start = Some(wait_loaded(session)?.id);
        let mut setup = Setup::new(&bot, self.choices.clone());
        setup.make_room(session)?;

        let map = read(session, |session| session.map())?;
        if map.instance != Instance::Outpost {
            return Ok(());
        }
        setup.start = Some(map.id);
        play.places.replace(setup.prepare(session)?);
        if hard_mode.is_some() && self.mode.replace(Some(setup.mode)) != Some(setup.mode) {
            play.consumables.replace(setup.consumables());
        }
        self.add_heroes_again(session)
    }

    /// Outposts for small parties send heroes away.
    // TitleTour.au3: TitleTourAddHeroesAgain
    fn add_heroes_again(&self, session: &Session) -> Result<()> {
        let mut heroes = self.heroes.borrow_mut();
        let room = party_limit(session)?.saturating_sub(1) as usize;
        let wanted = heroes.len().min(room);
        let count = || read(session, |session| Ok(session.party()?.heroes.len()));
        let there = count()?;
        if there >= wanted {
            return Ok(());
        }
        session.info(format!(
            "Adding the heroes again: {there} of {wanted} are in the party"
        ));
        let mut missing = Vec::new();
        for &hero in heroes.iter() {
            if count()? < wanted && !add_hero(session, hero)? {
                let name = gw_data::heroes::by_id(hero).map_or("A hero", |hero| hero.display_name);
                session.warn(format!("{name} could not be added"));
                missing.push(hero);
            }
        }
        // Not tried again in every town
        heroes.retain(|hero| !missing.contains(hero));
        Ok(())
    }
}
