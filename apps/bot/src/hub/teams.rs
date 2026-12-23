//! The user's own teams: changing them, filling one from the game, and which bots play with them.

use std::path::Path;

use gw_core::{ClientId, Profession, Result};
use gw_data::heroes::{HEROES, Hero, by_name};
use gw_json::OwnTeam;
use gw_json::setup::TEAMS_FILE;
use gw_json::teams::{Team, TeamHero, Teams};
use gw_json::template::{self, Template};

use super::{Client, Hub};
use crate::builds;
use crate::import::Imported;

/// What the page with the teams knows, apart from the teams.
#[derive(Default)]
pub(super) struct Page {
    /// The size of the team that is shown, if not the largest.
    size: Option<usize>,
    /// `None` until the file was read for the first time. Then why it cannot be used, if so.
    file: Option<Option<String>>,
    /// A team was changed while the file was being read, so what comes from there is old.
    changed_meanwhile: bool,
    /// The client whose party is being read, and the size of the team that it becomes.
    imports: Option<(ClientId, usize)>,
    /// Import was pressed, and the team is not empty.
    asks: bool,
    /// What the last import or change has led to, and whether that is a problem.
    said: Option<(bool, String)>,
    /// Why what was pasted for this member was not taken.
    wrong: Option<(Place, String)>,
}

/// Somebody in a team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Player,
    /// Counted from 0.
    Hero(usize),
}

/// A member of the shown team, as shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberRow {
    pub place: Place,
    pub name: String,
    pub code: String,
    pub loads_build: bool,
    /// `None` without a code.
    pub template: Option<Template>,
    /// Something is wrong with the hero or the build.
    pub problem: Option<String>,
}

impl Hub {
    /// Takes the teams that were just read, or keeps those that are newer.
    pub(super) fn teams_read(&mut self, old: Teams) {
        if std::mem::take(&mut self.team_page.changed_meanwhile) {
            self.bots.teams = old;
            self.team_page.file = Some(None);
        } else {
            self.team_page.file = Some(self.bots.teams_problem.take());
        }
    }

    /// Everyone in the shown team, with the player.
    pub fn team_size(&self) -> usize {
        self.team_page.size.unwrap_or(8)
    }

    pub fn show_team(&mut self, size: usize) {
        self.team_page.size = Some(size);
        self.team_page.asks = false;
        self.team_page.said = None;
        self.team_page.wrong = None;
    }

    fn shown_team(&self) -> Option<&Team> {
        self.bots.teams.team(self.team_size())
    }

    /// The player, then the heroes. Empty places are left out.
    pub fn team_rows(&self) -> Vec<MemberRow> {
        let Some(team) = self.shown_team() else {
            return Vec::new();
        };
        let row = |place, name: &str, loads_build, code: &str| {
            let code = code.trim();
            let read = (!code.is_empty()).then(|| template::read(code));
            let hero = by_name(name);
            let wrong = self.team_page.wrong.as_ref().filter(|(at, _)| *at == place);
            let problem = match (wrong, &read) {
                (Some((_, reason)), _) => Some(format!("{reason}. Nothing was changed")),
                _ if hero.is_none() && place != Place::Player => {
                    Some("There is no hero with this name".into())
                }
                (None, Some(Err(reason))) => Some(format!("The code cannot be read: {reason}")),
                (None, Some(Ok(template))) => hero
                    .and_then(|hero| hero.profession)
                    .filter(|is| *is != template.primary)
                    .map(|is| wrong_profession(is, template.primary)),
                (None, None) => None,
            };
            MemberRow {
                place,
                name: hero.map_or(name, |hero| hero.display_name).to_owned(),
                code: code.to_owned(),
                loads_build,
                template: read.and_then(|read| read.ok()),
                problem,
            }
        };
        let player = row(
            Place::Player,
            "You",
            team.load_player_build,
            &team.player_build,
        );
        let heroes = team.heroes().iter().enumerate();
        let heroes = heroes.filter(|(_, hero)| !hero.name.is_empty());
        let heroes = heroes
            .map(|(place, hero)| row(Place::Hero(place), &hero.name, hero.load_build, &hero.build));
        [player].into_iter().chain(heroes).collect()
    }

    /// How many heroes can still be added to the shown team.
    pub fn free_places(&self) -> usize {
        let heroes = self.shown_team().map_or(&[][..], Team::heroes);
        heroes.iter().filter(|hero| hero.name.is_empty()).count()
    }

    /// The builds of everyone in the shown team are loaded.
    pub fn loads_all_builds(&self) -> bool {
        self.shown_team().is_some_and(|team| team.load_all_builds)
    }

    /// The heroes that fit a search, without those that are in the shown team.
    pub fn heroes_to_choose(&self, search: &str) -> Vec<&'static Hero> {
        let search = search.to_lowercase();
        let team = self.shown_team().map_or(&[][..], Team::heroes);
        let is_there = |hero: &Hero| {
            let mut team = team.iter().filter_map(|one| by_name(&one.name));
            team.any(|one| one.id == hero.id)
        };
        let fits = |hero: &Hero| {
            let profession = hero.profession.map_or("", Profession::name);
            let text = format!("{} {profession}", hero.display_name).to_lowercase();
            search.split_whitespace().all(|word| text.contains(word))
        };
        let heroes = HEROES.iter().filter(|hero| fits(hero) && !is_there(hero));
        let mut heroes: Vec<_> = heroes.collect();
        heroes.sort_by_key(|hero| hero.display_name);
        heroes
    }

    // Changing them

    /// `None` if they can be changed.
    pub fn why_not_change_teams(&self) -> Option<String> {
        let uses_teams = |client: &Client| client.run.as_ref().is_some_and(|run| run.uses_teams);
        match &self.team_page.file {
            None => Some("Your teams are being read...".into()),
            Some(Some(problem)) => Some(format!(
                "Your teams cannot be changed, so that nothing is lost: {problem}. Correct conf/{TEAMS_FILE} or take it \
                 away, and press \"Reload\" on the left."
            )),
            _ if self.team_page.imports.is_some() => Some("The party is being read...".into()),
            // Every run reads them when it begins, and a team can be half done then
            // BotsHub-GUI.au3: SetTeamControlsEnabled
            _ if self.clients.iter().any(uses_teams) => Some(
                "A bot that can play with your teams is running. Stop it to change them.".into(),
            ),
            Some(None) => None,
        }
    }

    pub fn can_change_teams(&self) -> bool {
        self.why_not_change_teams().is_none()
    }

    /// Every change is saved at once. False if it was not made.
    // BotsHub-GUI.au3: GuiTeamTabButtonHandler
    fn change_team(&mut self, size: usize, change: impl FnOnce(&mut Team)) -> bool {
        self.team_page.asks = false;
        self.team_page.said = None;
        self.team_page.wrong = None;
        if !self.can_change_teams() {
            return false;
        }
        let path = self.conf().join(TEAMS_FILE);
        // The original or an editor may have changed it since
        let mut teams = match Teams::load(&path) {
            Ok(teams) => teams,
            Err(error) => {
                self.team_page.file = Some(Some(error.to_string()));
                return false;
            }
        };
        let Some(team) = teams.team_mut(size) else {
            return false;
        };
        change(team);
        // So that the places are those in the party
        team.heroes_mut().sort_by_key(|hero| hero.name.is_empty());
        let mut heroes = team.heroes().iter().filter(|hero| !hero.name.is_empty());
        let loads_all = team.load_player_build && heroes.all(|hero| hero.load_build);
        team.load_all_builds = loads_all;
        if let Err(error) = teams.save(&path) {
            self.team_page.said = Some((true, format!("The change could not be saved: {error}")));
            return false;
        }
        self.bots.teams = teams;
        self.team_page.changed_meanwhile = self.is_reading;
        self.load_team_skills();
        true
    }

    fn change_hero(&mut self, place: usize, change: impl FnOnce(&mut TeamHero)) {
        self.change_team(self.team_size(), |team| {
            if let Some(hero) = team.heroes_mut().get_mut(place) {
                change(hero);
            }
        });
    }

    /// `None` for the next free place. In place of another hero, it gets the build of that one.
    pub fn choose_hero(&mut self, place: Option<usize>, hero: &Hero) {
        let name = hero.display_name;
        self.change_team(self.team_size(), |team| {
            let heroes = team.heroes_mut();
            let free = heroes.iter().position(|hero| hero.name.is_empty());
            if let Some(hero) = place.or(free).and_then(|place| heroes.get_mut(place)) {
                hero.name = name.to_owned();
            }
        });
    }

    /// Those behind it move up.
    pub fn remove_hero(&mut self, place: usize) {
        self.change_hero(place, |hero| *hero = TeamHero::default());
    }

    pub fn can_move_hero(&self, place: usize, up: bool) -> bool {
        self.can_change_teams() && self.neighbour(place, up).is_some()
    }

    /// The next hero in this direction.
    fn neighbour(&self, place: usize, up: bool) -> Option<usize> {
        let heroes = self.shown_team()?.heroes().iter().enumerate();
        let mut places = heroes
            .filter(|(_, hero)| !hero.name.is_empty())
            .map(|(place, _)| place);
        match up {
            true => places.rfind(|other| *other < place),
            false => places.find(|other| *other > place),
        }
    }

    pub fn move_hero(&mut self, place: usize, up: bool) {
        let Some(other) = self.neighbour(place, up) else {
            return;
        };
        self.change_team(self.team_size(), |team| {
            let heroes = team.heroes_mut();
            if place.max(other) < heroes.len() {
                heroes.swap(place, other);
            }
        });
    }

    /// Takes a template code, which is then loaded too. Anything else changes nothing.
    pub fn paste_build(&mut self, place: Place, pasted: &str) {
        let code = pasted.trim();
        let read = match code {
            "" => Err("There is no text to paste. Copy a template code first".into()),
            _ => template::read(code)
                .map_err(|reason| format!("What you pasted is not a template code: {reason}")),
        };
        match read {
            Ok(_) => self.set_build(place, code, true),
            Err(reason) => {
                self.team_page.said = None;
                self.team_page.wrong = Some((place, reason));
            }
        }
    }

    pub fn forget_build(&mut self, place: Place) {
        self.set_build(place, "", false);
    }

    fn set_build(&mut self, place: Place, code: &str, load: bool) {
        self.change_team(self.team_size(), |team| {
            let member = match place {
                Place::Player => Some((&mut team.player_build, &mut team.load_player_build)),
                Place::Hero(place) => team
                    .heroes_mut()
                    .get_mut(place)
                    .map(|hero| (&mut hero.build, &mut hero.load_build)),
            };
            if let Some((build, loads)) = member {
                *build = code.to_owned();
                *loads = load;
            }
        });
    }

    /// Without it, the member plays with the skills it has.
    pub fn switch_load_build(&mut self, place: Place) {
        match place {
            Place::Player => {
                self.change_team(self.team_size(), |team| team.load_player_build ^= true);
            }
            Place::Hero(place) => self.change_hero(place, |hero| hero.load_build ^= true),
        }
    }

    pub fn switch_load_all(&mut self) {
        let load = !self.loads_all_builds();
        self.change_team(self.team_size(), |team| {
            team.load_player_build = load;
            // Also the empty places, for heroes that come later
            for hero in team.heroes_mut() {
                hero.load_build = load;
            }
        });
    }

    // From the game

    /// `None` if the party of the selected client can be imported.
    pub fn why_not_import(&self) -> Option<&'static str> {
        match self.client() {
            _ if !self.can_change_teams() => Some(""),
            None => Some("Choose a game client."),
            Some(client) if client.is_closed => Some("This game client was closed."),
            // It may be changing the party
            Some(client) if client.is_running() => Some("A bot is running on this client."),
            Some(_) => None,
        }
    }

    /// The shown team is not empty, and Import has to be confirmed.
    pub fn asks_to_replace(&self) -> bool {
        self.team_page.asks
    }

    pub fn keep_team(&mut self) {
        self.team_page.asks = false;
    }

    /// Makes the party of the selected client the shown team. Only asks first, if somebody is in the team.
    // BotsHub-GUI.au3: ImportTeamFromGame
    pub fn import_party(&mut self) {
        let is_used = self.shown_team().is_some_and(|team| {
            let mut heroes = team.heroes().iter();
            !team.player_build.is_empty() || heroes.any(|hero| !hero.name.is_empty())
        });
        let Some(client) = self.client.filter(|_| self.why_not_import().is_none()) else {
            return;
        };
        self.team_page.said = None;
        self.team_page.wrong = None;
        if is_used && !self.team_page.asks {
            self.team_page.asks = true;
            return;
        }
        self.team_page.asks = false;
        let size = self.team_size();
        self.team_page.imports = Some((client, size));
        self.workers.import_party(client, self.game(), size - 1);
    }

    pub(super) fn party_read(&mut self, client: ClientId, read: Result<Imported>) {
        let Some((_, size)) = self.team_page.imports.take_if(|(from, _)| *from == client) else {
            return;
        };
        let party = match read {
            Ok(party) => party,
            Err(error) => {
                let text = format!("The party was not imported: {error}");
                self.team_page.said = Some((true, text));
                return;
            }
        };
        let mut text = said_about(&party, size);
        if self
            .shown_team()
            .is_some_and(|team| !team.load_player_build)
        {
            text += " Your own build is loaded only if you switch that on.";
        }
        let changed = self.change_team(size, |team| fill(team, &party));
        if changed {
            self.team_page.said = Some((false, text));
        } else if self.team_page.said.is_none() {
            self.team_page.said = Some((true, "The party was not imported.".into()));
        }
    }

    /// What the last import or change has led to, and whether that is a problem.
    pub fn said_about_team(&self) -> Option<(bool, &str)> {
        let (is_problem, text) = self.team_page.said.as_ref()?;
        Some((*is_problem, text))
    }

    /// Pictures and descriptions for all that can be seen on the page with the teams.
    pub fn load_team_skills(&mut self) {
        self.ask_for_skills(self.skills_of_teams());
    }

    // Which bots play with them

    /// What the selected bot, with its variant, says about the user's own team. `None` if its file has mistakes.
    pub fn own_team(&self) -> Option<OwnTeam> {
        self.own_team_of(self.bot.as_deref()?, self.variant())
    }

    fn own_team_of(&self, bot: &Path, variant: Option<&str>) -> Option<OwnTeam> {
        let bot = self.bots().iter().find(|one| one.path == bot)?;
        if bot.campaign.is_some() {
            return Some(OwnTeam::Always);
        }
        let place = variant.and_then(|variant| bot.variants.iter().position(|one| one == variant));
        let builds = bot.builds.get(place.map_or(0, |place| place + 1));
        builds.map(|builds| builds.own_team)
    }

    /// The user wants this bot to be played with the own team. It may not be possible.
    pub(super) fn wants_own_team(&self, bot: &Path) -> bool {
        let key = self.key_of(bot);
        key.is_some_and(|key| self.settings.own_teams.contains(&key))
    }

    pub fn is_own_team_on(&self) -> bool {
        self.bot
            .as_deref()
            .is_some_and(|bot| self.wants_own_team(bot))
    }

    /// Not while it runs: with Repeat, the next run would have another party.
    pub fn can_switch_own_team(&self) -> bool {
        let is_played = |client: &Client| {
            let run = client.run.as_ref();
            run.is_some_and(|run| Some(&run.path) == self.bot.as_ref())
        };
        self.own_team() == Some(OwnTeam::Possible) && !self.clients.iter().any(is_played)
    }

    /// From the next run of the selected bot on.
    // BotsHub-GUI.au3: Set up the team automatically, by party size (this bot)
    pub fn switch_own_team(&mut self) {
        let key = self.bot.as_deref().and_then(|bot| self.key_of(bot));
        let Some(key) = key.filter(|_| self.can_switch_own_team()) else {
            return;
        };
        if !self.settings.own_teams.remove(&key) {
            self.settings.own_teams.insert(key);
        }
        self.save();
        self.load_skills();
    }

    /// Whether the user's own team plays the selected bot.
    pub fn brings_own_team(&self) -> bool {
        match self.own_team() {
            Some(OwnTeam::Always) => true,
            Some(OwnTeam::Possible) => self.is_own_team_on(),
            _ => false,
        }
    }

    /// Whether a run of this bot may look at the teams.
    pub(super) fn uses_teams(&self, bot: &Path, variant: Option<&str>) -> bool {
        match self.own_team_of(bot, variant) {
            // Scripts that get ready in other towns: see decision 223
            Some(OwnTeam::Always | OwnTeam::NotAtStart) => true,
            Some(OwnTeam::Possible) => self.wants_own_team(bot),
            _ => false,
        }
    }
}

fn wrong_profession(is: Profession, build: Profession) -> String {
    format!(
        "This build is for another profession: {}, not {}",
        builds::profession_name(build),
        builds::profession_name(is)
    )
}

/// The switch for the build of the player stays as it was.
// Utils-Party.au3: ImportPartyToTeam
fn fill(team: &mut Team, party: &Imported) {
    team.player_build.clone_from(&party.player_build);
    let mut heroes = party.heroes.iter();
    for place in team.heroes_mut() {
        *place = match heroes.next() {
            Some((name, build)) => TeamHero {
                name: (*name).to_owned(),
                load_build: true,
                build: build.clone(),
            },
            None => TeamHero::default(),
        };
    }
}

fn said_about(party: &Imported, size: usize) -> String {
    let count = party.heroes.len();
    let mut text = match count {
        1 => "1 hero and its build were imported.".to_owned(),
        _ => format!("{count} heroes and their builds were imported."),
    };
    let left = party.count - count - party.unknown;
    if left > 0 {
        text += &format!(
            " The party has {}, and only the first {count} fit into a team of {size}.",
            party.count
        );
    }
    if party.unknown > 0 {
        text += &format!(
            " Left out, as this program does not know them: {}.",
            party.unknown
        );
    }
    if party.has_other_players {
        text += " Other players are in the party: look whether all of these heroes are yours.";
    }
    text
}
