//! The user's own teams for 4, 6 and 8 players, in the file that BotsHub uses too: `conf/teams.json`.
//!
//! The file is personal and never part of the repository.

use std::path::Path;
use std::{fs, io};

use gw_api::teams::HeroPlan;
use gw_core::{AttributeId, Build, HeroBehaviour};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::{Map, Value};

use crate::format::{Behaviour, HeroSetup};
use crate::template::{self, Template};

/// Party sizes that have a team, with the player.
// GWA2_ID.au3: ID_TEAM_SIZE_SMALL, ID_TEAM_SIZE_MEDIUM, ID_TEAM_SIZE_LARGE
const SIZES: [usize; 3] = [4, 6, 8];

/// One team for each size, the smallest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teams([Team; 3]);

/// The user's team for one party size. What is empty was never chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    size: usize,
    /// Only the state of a checkbox in the window: it changes all the others.
    pub load_all_builds: bool,
    pub load_player_build: bool,
    /// Template code.
    pub player_build: String,
    /// Always one less than the size.
    heroes: Vec<TeamHero>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamHero {
    /// As it is shown, such as `General Morgahn`. Empty if the place is.
    pub name: String,
    pub load_build: bool,
    /// Template code.
    pub build: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TeamsError {
    #[error("the file of the teams: {0}")]
    File(#[from] io::Error),
    #[error("the file of the teams is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Names the field.
    #[error("in the file of the teams, {0} has the wrong type")]
    WrongType(String),
}

impl Default for Teams {
    /// Teams without anyone.
    fn default() -> Self {
        Self(SIZES.map(|size| Team {
            size,
            load_all_builds: false,
            load_player_build: false,
            player_build: String::new(),
            heroes: vec![TeamHero::default(); size - 1],
        }))
    }
}

impl Teams {
    /// Reads the file. Without one the teams are empty.
    // Utils-Party.au3: LoadPartyTeams
    pub fn load(path: &Path) -> Result<Self, TeamsError> {
        match fs::read_to_string(path) {
            Ok(text) => Self::read(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// Fields that are missing are empty, and others are ignored.
    // Utils-Party.au3: ReadPartyTeams
    pub fn read(text: &str) -> Result<Self, TeamsError> {
        // AutoIt writes one at the begin
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        let file: Map<String, Value> = serde_json::from_str(text)?;
        let mut teams = Self::default();
        for team in &mut teams.0 {
            let name = team_key(team.size);
            let fields = match file.get(&name) {
                Some(Value::Object(fields)) => fields,
                None | Some(Value::Null) => continue,
                Some(_) => return Err(TeamsError::WrongType(name)),
            };
            let fields = Fields { name, fields };
            team.load_all_builds = fields.flag("load_all_builds")?;
            team.load_player_build = fields.flag("load_player_build")?;
            team.player_build = fields.text("player_build")?;
            for (number, hero) in (1..).zip(&mut team.heroes) {
                let [name, load, build] = hero_keys(number);
                hero.name = fields.text(&name)?;
                hero.load_build = fields.flag(&load)?;
                hero.build = fields.text(&build)?;
            }
        }
        Ok(teams)
    }

    /// Writes the file, with its folder if that is missing. If it fails, the old file is still there.
    // Utils-Party.au3: SavePartyTeams
    pub fn save(&self, path: &Path) -> Result<(), TeamsError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("json.new");
        fs::write(&new, self.to_text()?)?;
        fs::rename(new, path)?;
        Ok(())
    }

    fn to_text(&self) -> Result<Vec<u8>, TeamsError> {
        let mut text = Vec::new();
        let format = serde_json::ser::PrettyFormatter::with_indent(b"\t");
        self.serialize(&mut serde_json::Serializer::with_formatter(
            &mut text, format,
        ))?;
        text.push(b'\n');
        Ok(text)
    }

    /// The smallest first.
    pub fn all(&self) -> &[Team] {
        &self.0
    }

    /// The team with exactly this size: 4, 6 or 8.
    pub fn team(&self, size: usize) -> Option<&Team> {
        self.0.iter().find(|team| team.size == size)
    }

    pub fn team_mut(&mut self, size: usize) -> Option<&mut Team> {
        self.0.iter_mut().find(|team| team.size == size)
    }

    /// The team for a map with this party limit: that of the same size or the next larger one, and if none of them has
    /// heroes, a smaller one. `None` if no team has any.
    // Utils-Party.au3: TeamSizeForParty
    pub fn for_party(&self, limit: usize) -> Option<&Team> {
        // Larger parties than any team get the largest one
        let fits = |team: &&Team| team.size >= limit.min(8);
        let (large, small): (Vec<_>, Vec<_>) = self.0.iter().partition(fits);
        let mut in_turn = large.into_iter().chain(small.into_iter().rev());
        in_turn.find(|team| team.heroes.iter().any(|hero| !hero.name.is_empty()))
    }
}

impl Team {
    /// Everyone in it, with the player.
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn heroes(&self) -> &[TeamHero] {
        &self.heroes
    }

    pub fn heroes_mut(&mut self) -> &mut [TeamHero] {
        &mut self.heroes
    }

    /// The build to load for the player, or why its code cannot be read. `None`: what the character has.
    // Utils-Party.au3: SetupPlayerOfTeam
    pub fn player(&self) -> Result<Option<Build>, String> {
        build(self.load_player_build, &self.player_build)
            .map_err(|reason| format!("the build of the player: {reason}"))
    }

    /// The heroes for [`gw_api::teams::set_up_heroes`], and what is wrong with the others. As in the original, a hero with a
    /// wrong code still comes along, with the build it has.
    // Utils-Party.au3: SetupHeroesOfTeam
    pub fn plans(&self) -> (Vec<HeroPlan>, Vec<String>) {
        let mut plans = Vec::new();
        let mut problems = Vec::new();
        for hero in self.heroes.iter().filter(|hero| !hero.name.is_empty()) {
            let Some(known) = gw_data::heroes::by_name(&hero.name) else {
                problems.push(format!("there is no hero {:?}", hero.name));
                continue;
            };
            let mut plan = HeroPlan::new(known.id);
            match build(hero.load_build, &hero.build) {
                Ok(build) => plan.build = build,
                Err(reason) => problems.push(format!("the build of {}: {reason}", hero.name)),
            }
            plans.push(plan);
        }
        (plans, problems)
    }
}

fn build(load: bool, code: &str) -> Result<Option<Build>, String> {
    // BotsHub-Builds.au3: DecodeSkillTemplate. Spaces come along when a code is copied
    let code = code.trim();
    if !load || code.is_empty() {
        return Ok(None);
    }
    template::read(code).map(|template| Some((&template).into()))
}

impl From<&Template> for Build {
    fn from(template: &Template) -> Self {
        let attributes = template.attributes.iter();
        Self {
            primary: template.primary,
            secondary: template.secondary,
            attributes: attributes
                .map(|(id, rank)| (AttributeId(id.0), *rank))
                .collect(),
            skills: template.skills,
        }
    }
}

impl From<&Build> for Template {
    fn from(build: &Build) -> Self {
        let attributes = build.attributes.iter();
        Self {
            primary: build.primary,
            secondary: build.secondary,
            attributes: attributes
                .map(|(id, rank)| (gw_data::AttributeId(id.0), *rank))
                .collect(),
            skills: build.skills,
        }
    }
}

/// A hero from the file of a bot. [`HeroSetup::with`] is left to the caller.
impl From<&HeroSetup> for HeroPlan {
    fn from(hero: &HeroSetup) -> Self {
        Self {
            heroes: hero.heroes.iter().map(|hero| hero.id).collect(),
            profession: hero.profession,
            build: hero.build.as_ref().map(|build| (&build.template).into()),
            build_is_optional: false,
            behaviour: hero.behaviour.map(Into::into),
            disabled_skills: hero.disabled_skills.clone(),
        }
    }
}

impl From<Behaviour> for HeroBehaviour {
    fn from(behaviour: Behaviour) -> Self {
        match behaviour {
            Behaviour::Fight => Self::Fight,
            Behaviour::Guard => Self::Guard,
            Behaviour::Avoid => Self::Avoid,
        }
    }
}

struct Fields<'a> {
    name: String,
    fields: &'a Map<String, Value>,
}

// Utils-Party.au3: TeamGet
impl Fields<'_> {
    fn text(&self, key: &str) -> Result<String, TeamsError> {
        match self.fields.get(key) {
            None | Some(Value::Null) => Ok(String::new()),
            Some(Value::String(text)) => Ok(text.clone()),
            Some(_) => Err(self.wrong(key)),
        }
    }

    fn flag(&self, key: &str) -> Result<bool, TeamsError> {
        match self.fields.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(flag)) => Ok(*flag),
            Some(_) => Err(self.wrong(key)),
        }
    }

    fn wrong(&self, key: &str) -> TeamsError {
        TeamsError::WrongType(format!("{}.{key}", self.name))
    }
}

fn team_key(size: usize) -> String {
    format!("team_{size}")
}

/// Name, whether to load the build, and the build.
// Utils-Party.au3: TeamOptionNames
fn hero_keys(number: usize) -> [String; 3] {
    [
        format!("hero_{number}"),
        format!("load_hero_{number}_build"),
        format!("hero_{number}_build"),
    ]
}

impl Serialize for Teams {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|team| (team_key(team.size), team)))
    }
}

impl Serialize for Team {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("load_all_builds", &self.load_all_builds)?;
        map.serialize_entry("load_player_build", &self.load_player_build)?;
        map.serialize_entry("player_build", &self.player_build)?;
        for (number, hero) in (1..).zip(&self.heroes) {
            let [name, load, build] = hero_keys(number);
            map.serialize_entry(&name, &hero.name)?;
            map.serialize_entry(&load, &hero.load_build)?;
            map.serialize_entry(&build, &hero.build)?;
        }
        map.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{HeroId, Profession, SkillSlot};

    // JadeBrotherhood.au3: JB_HERO_SKILLBAR, for a Paragon
    const CODE: &str = "OQijEqmMKODbe8O2Efjrx0bWMA";

    /// A made-up team of 4, as _JSON_Generate of JSON.au3 writes it. Only a part of it: a file can be older than a field.
    fn small() -> String {
        [
            "\u{FEFF}{",
            "\t\"team_4\": {",
            "\t\t\"load_all_builds\": true,",
            "\t\t\"load_player_build\": false,",
            "\t\t\"player_build\": \"OQijEqmMKODbe8O2Efjrx0bWMA\",",
            "\t\t\"hero_1\": \"General Morgahn\",",
            "\t\t\"load_hero_1_build\": true,",
            "\t\t\"hero_1_build\": \"OQijEqmMKODbe8O2Efjrx0bWMA\",",
            "\t\t\"hero_2\": \"\",",
            "\t\t\"hero_3\": \"Koss\",",
            "\t\t\"load_hero_3_build\": false,",
            "\t\t\"hero_3_build\": \"no code\"",
            "\t}",
            "}",
        ]
        .join("\r\n")
    }

    fn with_heroes(sizes: &[usize]) -> Teams {
        let mut teams = Teams::default();
        for size in sizes {
            teams.team_mut(*size).unwrap().heroes_mut()[0].name = "Koss".to_owned();
        }
        teams
    }

    #[test]
    fn a_file_of_botshub_becomes_plans() {
        let teams = Teams::read(&small()).unwrap();
        let team = teams.team(4).unwrap();
        assert_eq!(team.heroes().len(), 3);
        // The build is there, but shall not be loaded
        assert_eq!(team.player(), Ok(None));
        let (plans, problems) = team.plans();
        assert_eq!(problems, [] as [String; 0]);
        // Without the empty place between them
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].heroes, [HeroId(11)]);
        let build = plans[0].build.as_ref().unwrap();
        assert_eq!(build.primary, Profession::Paragon);
        // Command
        assert_eq!(build.rank(AttributeId(38)), 12);
        // His code is wrong, but it shall not be loaded
        assert_eq!(plans[1], HeroPlan::new(HeroId(6)));
        assert_eq!(teams.team(8), Teams::default().team(8));
    }

    #[test]
    fn what_is_saved_can_be_read_by_both_programs() {
        let folder = std::env::temp_dir().join(format!("rust4gw-teams-{}", std::process::id()));
        let path = folder.join("conf").join("teams.json");
        assert_eq!(Teams::load(&path).unwrap(), Teams::default());

        let teams = Teams::read(&small()).unwrap();
        teams.save(&path).unwrap();
        teams.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let loaded = Teams::load(&path);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(loaded.unwrap(), teams);

        // Utils-Party.au3: SavePartyTeams writes every option of each team
        let file: Value = serde_json::from_str(&text).unwrap();
        let options = |team: &str| file[team].as_object().unwrap().len();
        let sizes = ["team_4", "team_6", "team_8"].map(options);
        assert_eq!(sizes, [3 + 3 * 3, 3 + 3 * 5, 3 + 3 * 7]);
        assert_eq!(file["team_4"]["hero_1_build"], CODE);
        assert_eq!(file["team_4"]["load_hero_1_build"], true);
        assert_eq!(file["team_8"]["hero_7"], "");
    }

    #[test]
    fn a_broken_file_is_an_error_that_says_where() {
        assert!(matches!(Teams::read("{"), Err(TeamsError::Json(_))));
        let error = Teams::read(r#"{"team_6": {"hero_5": 3}}"#).unwrap_err();
        assert!(error.to_string().contains("team_6.hero_5"), "{error}");
        let error = Teams::read(r#"{"team_6": []}"#).unwrap_err();
        assert!(error.to_string().contains("team_6"), "{error}");
    }

    #[test]
    fn a_wrong_hero_or_code_is_named_and_the_rest_stays() {
        let mut teams = with_heroes(&[8]);
        let team = teams.team_mut(8).unwrap();
        team.heroes_mut()[0].load_build = true;
        team.heroes_mut()[0].build = "OQij".to_owned();
        team.heroes_mut()[1].name = "Nobody".to_owned();
        team.load_player_build = true;
        team.player_build = format!(" {CODE}\r\n");
        let (plans, problems) = team.plans();
        assert_eq!(plans, [HeroPlan::new(HeroId(6))]);
        assert_eq!(problems.len(), 2);
        assert!(problems[0].contains("Koss"));
        assert!(problems[1].contains("Nobody"));
        assert!(team.player().unwrap().is_some());
        team.player_build = "?".to_owned();
        assert!(team.player().is_err());
    }

    #[test]
    fn the_team_for_a_party_is_the_next_larger_one_then_a_smaller_one() {
        let size = |teams: &[usize], limit| with_heroes(teams).for_party(limit).map(Team::size);
        assert_eq!(size(&[4, 6, 8], 4), Some(4));
        assert_eq!(size(&[4, 6, 8], 5), Some(6));
        assert_eq!(size(&[4, 6, 8], 12), Some(8));
        assert_eq!(size(&[4, 8], 6), Some(8));
        assert_eq!(size(&[4, 6], 8), Some(6));
        assert_eq!(size(&[4], 12), Some(4));
        assert_eq!(size(&[], 8), None);
    }

    #[test]
    fn a_hero_of_a_bot_becomes_a_plan() {
        let hero = HeroSetup {
            heroes: vec![gw_data::heroes::by_name("Koss").unwrap()],
            profession: Some(Profession::Warrior),
            build: None,
            behaviour: Some(Behaviour::Avoid),
            disabled_skills: SkillSlot::all().collect(),
            with: None,
        };
        let plan = HeroPlan::from(&hero);
        assert_eq!(plan.heroes, [HeroId(6)]);
        assert_eq!(plan.behaviour, Some(HeroBehaviour::Avoid));
        assert_eq!(plan.disabled_skills.len(), 8);
    }
}
