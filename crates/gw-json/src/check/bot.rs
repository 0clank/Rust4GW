//! Reads bots.

use std::collections::HashSet;
use std::path::PathBuf;

use gw_core::{MapId, ModelId, Profession, SkillSlot};
use gw_data::{Hero, ITEMS, TITLES, TitleId, ZaishenKind, heroes, zaishen};
use serde_json::{Map, Value};

use super::action::{BEHAVIOURS, FACTIONS};
use super::reader::{Fields, Node, Reader};
use crate::format::{
    Action, ActionKind, Bot, BountyBot, Build, Consumables, Farmed, Fight, HeroSetup, Mode,
    PartySetup, Permission, Play, Player, Story, StoryCampaign, Team, Variant, Zaishen,
};
use crate::mistake::field;
use crate::template;

/// Heroes that fit into a party.
const MAX_HEROES: usize = 7;

/// What a variant is a variant of. `name` is its own.
const NOT_IN_VARIANTS: [&str; 4] = ["format", "version", "category", "variants"];

impl Reader<'_> {
    pub fn bot_with_variants(&mut self, mut fields: Fields) -> Option<Bot> {
        let variants = fields.take("variants");
        let base = fields.left.clone();
        let bot = self.bot(fields);
        let variants = variants.and_then(|node| {
            // Mistakes of the bot itself are not repeated for every variant
            let known: HashSet<_> = self.mistakes.iter().cloned().collect();
            self.list(node, |r, node| r.variant(node, &base, &known))
        });
        Some(Bot {
            variants: variants.unwrap_or_default(),
            ..bot?
        })
    }

    /// Reads the bot with the changes of the variant in it, so that these are checked like the bot.
    fn variant(
        &mut self,
        node: Node,
        base: &Map<String, Value>,
        known: &HashSet<(String, String)>,
    ) -> Option<Variant> {
        let mut changes = self.object(node)?;
        let name = self.need(&mut changes, "name", Self::text);
        for name in NOT_IN_VARIANTS {
            if changes.left.remove(name).is_some() {
                let place = field(&changes.place, name);
                self.report(&place, "cannot be changed by a variant");
            }
        }
        let mut bot = base.clone();
        merge(&mut bot, changes.left);
        let mut reader = Reader::new(self.now, self.folder);
        let bot = reader.bot(Fields::new(changes.place.clone(), bot));
        let prefix = field(&changes.place, "");
        let new = reader.mistakes.into_iter().filter(|(place, reason)| {
            let place = place.strip_prefix(&prefix).unwrap_or(place);
            !known.contains(&(place.into(), reason.clone()))
        });
        self.mistakes.extend(new);
        Some(Variant {
            name: name?,
            bot: bot?,
        })
    }

    /// Everything but `format`, `version` and `variants`.
    fn bot(&mut self, mut fields: Fields) -> Option<Bot> {
        let f = &mut fields;
        let name = self.need(f, "name", Self::text);
        let category = self.need(f, "category", Self::text);
        let gives = self.maybe(f, "gives", |r, node| {
            r.some(node, |r, node| r.one_of(node, &Farmed::ALL))
        });
        let story = self.maybe(f, "story", Self::story);
        let description = self.maybe(f, "description", Self::text);
        let duration = match f.left.contains_key("planned") {
            // Nobody has played it to know
            true => Some(self.maybe(f, "duration", Self::minutes).unwrap_or_default()),
            false => self.need(f, "duration", Self::minutes),
        };
        let max_duration = self.maybe(f, "max_duration", Self::minutes);
        if let (Some(duration), Some(max)) = (duration, max_duration)
            && max < duration
        {
            self.report(&field(&f.place, "max_duration"), "is less than `duration`");
        }
        let free_slots = self.maybe(f, "free_slots", |r, node| r.whole(node, 0, u32::MAX));

        let start = self.need(f, "start", Self::start);
        let mode = self.maybe(f, "mode", |r, node| {
            let modes = [
                ("hard", Mode::Hard),
                ("normal", Mode::Normal),
                ("user", Mode::User),
            ];
            r.one_of(node, &modes)
        });
        let title = self.maybe(f, "title", Self::title);
        let faction = self.maybe(f, "faction", |r, node| r.one_of(node, &FACTIONS));
        let gold = self.maybe(f, "gold", |r, node| r.whole(node, 0, u32::MAX));
        let consumables = self.maybe(f, "use", Self::consumables);

        let player = self.maybe(f, "player", |r, node| r.some(node, Self::player));
        let party = self.maybe(f, "party", Self::party);
        let fight = self.maybe(f, "fight", |r, node| {
            let mut fields = r.object(node)?;
            let fight = r.fight(&mut fields, Fight::default());
            r.finish(fields);
            Some(fight)
        });
        let fight = fight.unwrap_or_default();
        let record = self.maybe(f, "record", Self::flag);
        let ends_with_death = self.maybe(f, "ends_with_death", Self::flag);
        let play = self.play(f, fight);
        if start == Some(None) {
            let team = party.as_ref().map(|party| party.team).unwrap_or_default();
            let needs = [
                ("mode", !matches!(mode, None | Some(Mode::User))),
                ("faction", faction.is_some()),
                ("gold", gold.is_some()),
                ("party.team", team != Team::Keep),
                ("zaishen", matches!(play, Some(Play::Zaishen(_)))),
            ];
            for (name, _) in needs.into_iter().filter(|(_, is_there)| *is_there) {
                let place = field(&f.place, name);
                self.report(&place, needs_outpost(name));
            }
            if let Some(Play::Actions(actions)) = &play {
                let resigns = |action: &Action| action.kind == ActionKind::Resign;
                for index in (0..actions.len()).filter(|&index| resigns(&actions[index])) {
                    let place = field(&f.place, &format!("actions[{index}].do"));
                    self.report(&place, "needs a bot that starts in an outpost");
                }
            }
        }
        self.finish(fields);
        Some(Bot {
            name: name?,
            category: category?,
            gives: gives.unwrap_or_default(),
            story,
            description,
            duration: duration?,
            max_duration: max_duration.unwrap_or(duration?.saturating_mul(2)),
            free_slots: free_slots.unwrap_or(5),
            start: start?,
            mode: mode.unwrap_or_default(),
            title,
            faction,
            gold,
            consumables: consumables.unwrap_or_default(),
            player: player.unwrap_or_default(),
            party: party.unwrap_or_default(),
            fight,
            record: record.unwrap_or_default(),
            ends_with_death: ends_with_death.unwrap_or_default(),
            variants: Vec::new(),
            play: play?,
        })
    }

    /// The inner `None` is where the player stands.
    fn start(&mut self, node: Node) -> Option<Option<MapId>> {
        if node.value == "here" {
            return Some(None);
        }
        self.map(node).map(Some)
    }

    fn story(&mut self, node: Node) -> Option<Story> {
        let mut fields = self.object(node)?;
        let campaign = self.need(&mut fields, "campaign", |r, node| {
            r.one_of(node, &StoryCampaign::ALL.map(|one| (one.name(), one)))
        });
        let place = self.need(&mut fields, "place", |r, node| r.small(node, 1, u8::MAX));
        self.finish(fields);
        Some(Story {
            campaign: campaign?,
            place: place?,
        })
    }

    fn play(&mut self, fields: &mut Fields, fight: Fight) -> Option<Play> {
        let actions = fields.take("actions");
        let script = fields.take("script");
        let planned = fields.take("planned");
        let zaishen = fields.take("zaishen");
        let found = [&actions, &script, &planned, &zaishen];
        let found = found.iter().filter(|one| one.is_some()).count();
        if found != 1 {
            let reason = "a bot needs either `actions` or a `script`";
            let found = match found {
                0 => "none",
                2 => "both",
                _ => "several",
            };
            self.report(
                &fields.place,
                format!("{reason}, or else `planned`, and this has {found}"),
            );
        }
        // With several, the mistakes in all are of interest
        let planned = planned.and_then(|node| match node.value {
            Value::Bool(true) => Some(Play::Planned),
            _ => self.must_be(&node, "true"),
        });
        let script = script.and_then(|node| self.script(node));
        let zaishen = zaishen.and_then(|node| self.zaishen(node));
        let actions = actions.and_then(|node| self.some(node, |r, node| r.bot_action(node, fight)));
        actions
            .map(Play::Actions)
            .or_else(|| script.map(Play::Script))
            .or_else(|| zaishen.map(Play::Zaishen))
            .or(planned)
    }

    fn zaishen(&mut self, node: Node) -> Option<Zaishen> {
        let mut fields = self.object(node)?;
        let kinds = ZaishenKind::ALL.map(|kind| (kind.name(), kind));
        let quests = self.maybe(&mut fields, "quests", |r, node| {
            r.some(node, |r, node| r.one_of(node, &kinds))
        });
        let other_town = self.maybe(&mut fields, "other_town", Self::map);
        let missions = self.need(&mut fields, "missions", Self::bot_folder);
        let vanquish = self.need(&mut fields, "vanquish", Self::bot_file);
        let bounties = self.maybe(&mut fields, "bounties", |r, node| {
            r.some(node, Self::bounty_bot)
        });
        let scrolls = self.maybe(&mut fields, "scrolls", Self::flag);
        self.finish(fields);
        // Each once, and the vanquish last: it takes longest
        let quests = quests.unwrap_or(ZaishenKind::ALL.to_vec());
        let all = ZaishenKind::ALL.into_iter();
        Some(Zaishen {
            quests: all.filter(|kind| quests.contains(kind)).collect(),
            other_town,
            missions: missions?,
            vanquish: vanquish?,
            bounties: bounties.unwrap_or_default(),
            scrolls: scrolls.unwrap_or(false),
        })
    }

    fn bounty_bot(&mut self, node: Node) -> Option<BountyBot> {
        let mut fields = self.object(node)?;
        let name = self.need(&mut fields, "name", |r, node| {
            let place = node.place.clone();
            let name = r.text(node)?;
            let is_known = zaishen::all(ZaishenKind::Bounty).any(|bounty| bounty.name == name);
            if !is_known {
                r.report(&place, format!("there is no Zaishen bounty {name:?}"));
            }
            is_known.then_some(name)
        });
        let bot = self.need(&mut fields, "bot", Self::bot_file);
        let variant = self.maybe(&mut fields, "variant", Self::text);
        let scroll = self.maybe(&mut fields, "scroll", |r, node| {
            let place = node.place.clone();
            let name = r.text(node)?;
            let item = ITEMS.id(&name);
            if item.is_none() {
                r.report(&place, format!("there is no item {name:?}"));
            }
            item
        });
        self.finish(fields);
        Some(BountyBot {
            name: name?,
            bot: bot?,
            variant,
            scroll,
        })
    }

    /// A folder, seen from that of this file.
    fn bot_folder(&mut self, node: Node) -> Option<PathBuf> {
        let place = node.place.clone();
        let name = self.text(node)?;
        if name.starts_with('/') || name.contains(['\\', ':']) {
            let reason =
                "must be the way to a folder from that of this file, such as \"../missions\"";
            self.report(&place, reason);
            return None;
        }
        if self
            .folder
            .is_some_and(|folder| !folder.join(&name).is_dir())
        {
            self.report(&place, format!("there is no folder {name:?}"));
            return None;
        }
        Some(name.into())
    }

    /// Another file, seen from the folder of this one.
    pub fn bot_file(&mut self, node: Node) -> Option<PathBuf> {
        let place = node.place.clone();
        let name = self.text(node)?;
        if !name.ends_with(".json") || name.starts_with('/') || name.contains(['\\', ':']) {
            let reason = "must be the way to a bot from the folder of this file, such as \
                \"../missions/nightfall/chahbek_village.json\"";
            self.report(&place, reason);
            return None;
        }
        if self
            .folder
            .is_some_and(|folder| !folder.join(&name).is_file())
        {
            self.report(&place, format!("there is no file {name:?}"));
            return None;
        }
        Some(name.into())
    }

    fn script(&mut self, node: Node) -> Option<String> {
        let place = node.place.clone();
        let name = self.text(node)?;
        if !name.ends_with(".py") || name.contains(['/', '\\', ':']) {
            let reason =
                "must be the name of a Python file next to this file, such as \"warden.py\"";
            self.report(&place, reason);
            return None;
        }
        if self
            .folder
            .is_some_and(|folder| !folder.join(&name).is_file())
        {
            self.report(
                &place,
                format!("there is no file {name:?} next to this file"),
            );
            return None;
        }
        Some(name)
    }

    /// `"norn"` is `NORN_TITLE` in the tables.
    fn title(&mut self, node: Node) -> Option<TitleId> {
        let titles: Vec<_> = TITLES
            .iter()
            .map(|(name, id)| (name.trim_end_matches("_TITLE").to_lowercase(), id))
            .collect();
        let titles: Vec<_> = titles.iter().map(|(name, id)| (&**name, *id)).collect();
        self.one_of(node, &titles)
    }

    fn consumables(&mut self, node: Node) -> Option<Consumables> {
        let mut fields = self.object(node)?;
        let conset = self.maybe(&mut fields, "conset", Self::permission);
        let summoning_stone = self.maybe(&mut fields, "summoning_stone", Self::permission);
        let morale = self.maybe(&mut fields, "morale", Self::permission);
        let items = self.maybe(&mut fields, "items", Self::items);
        self.finish(fields);
        Some(Consumables {
            conset,
            summoning_stone,
            morale,
            items: items.unwrap_or_default(),
        })
    }

    fn items(&mut self, node: Node) -> Option<Vec<(ModelId, Permission)>> {
        let fields = self.object(node)?;
        let mut items = Vec::new();
        for (name, value) in fields.left {
            let place = field(&fields.place, &name);
            let id = ITEMS.id(&name);
            if id.is_none() {
                self.report(&place, format!("there is no item {name:?}"));
            }
            let permission = self.permission(Node { place, value });
            items.extend(id.zip(permission));
        }
        Some(items)
    }

    fn permission(&mut self, node: Node) -> Option<Permission> {
        let choices = [
            ("allowed", Permission::Allowed),
            ("required", Permission::Required),
        ];
        self.one_of(node, &choices)
    }

    fn player(&mut self, node: Node) -> Option<Player> {
        let mut fields = self.object(node)?;
        // The inner None is "any"
        let profession = self.need(&mut fields, "profession", |r, node| {
            if node.value == "any" {
                return Some(None);
            }
            r.profession(node).map(Some)
        });
        let build_place = field(&fields.place, "build");
        let build = self.maybe(&mut fields, "build", Self::build);
        let weapon_set = self.maybe(&mut fields, "weapon_set", |r, node| r.small(node, 1, 4));
        let equipment = self.maybe(&mut fields, "equipment", |r, node| {
            r.equipment(node, profession.flatten())
        });
        self.finish(fields);
        match (profession, &build) {
            (Some(Some(profession)), Some(build)) => {
                self.check_build(&build_place, build, profession, "the character");
            }
            (Some(None), Some(build)) => {
                let needed = build.template.primary.name();
                let reason = format!("is a build for a {needed}, but `profession` is \"any\"");
                self.report(&build_place, reason);
            }
            _ => {}
        }
        Some(Player {
            profession: profession?,
            build,
            weapon_set,
            equipment,
        })
    }

    fn build(&mut self, node: Node) -> Option<Build> {
        let place = node.place.clone();
        let code = self.text(node)?;
        match template::read(&code) {
            Ok(template) => Some(Build { code, template }),
            Err(reason) => {
                self.report(
                    &place,
                    format!("the template code cannot be read: {reason}"),
                );
                None
            }
        }
    }

    // GWA2.au3: LoadSkillTemplate refuses a build of another profession
    fn check_build(&mut self, place: &str, build: &Build, profession: Profession, who: &str) {
        let needed = build.template.primary;
        if needed != profession {
            let (needed, profession) = (needed.name(), profession.name());
            let reason = format!("is a build for a {needed}, but {who} is a {profession}");
            self.report(place, reason);
        }
    }

    fn party(&mut self, node: Node) -> Option<PartySetup> {
        let mut fields = self.object(node)?;
        let team = self.maybe(&mut fields, "team", |r, node| {
            let teams = [
                ("user", Team::User),
                ("bot", Team::Bot),
                ("none", Team::None),
                ("keep", Team::Keep),
            ];
            r.one_of(node, &teams)
        });
        // The largest party of the game has 12
        let size = self.maybe(&mut fields, "size", |r, node| r.small(node, 1, 12));
        let required = self.maybe(&mut fields, "required", Self::flag);
        let needs = self.maybe(&mut fields, "needs", |r, node| {
            r.some(node, Self::hero_name)
        });
        if needs.is_some() && !matches!(team, None | Some(Team::User)) {
            let place = field(&fields.place, "needs");
            self.report(&place, "is only for the team of the user");
        }
        let place = field(&fields.place, "heroes");
        if team == Some(Team::Bot) && !fields.left.contains_key("heroes") {
            self.report(&place, "is missing, but `team` is \"bot\"");
        }
        let heroes = self.maybe(&mut fields, "heroes", |r, node| {
            let heroes = r.some(node, Self::hero)?;
            r.check_hero_count(&place, &heroes, size);
            Some(heroes)
        });
        self.finish(fields);
        Some(PartySetup {
            team: team.unwrap_or_default(),
            size,
            required: required.unwrap_or(false),
            needs: needs.unwrap_or_default(),
            heroes: heroes.unwrap_or_default(),
        })
    }

    /// Heroes with `with` do not all come along, so they are counted for each profession of the player.
    fn check_hero_count(&mut self, place: &str, heroes: &[HeroSetup], size: Option<u8>) {
        let count = |player| {
            let comes = |hero: &&HeroSetup| hero.with.is_none_or(|with| with == player);
            heroes.iter().filter(comes).count()
        };
        let most = Profession::ALL.into_iter().map(count).max().unwrap_or(0);
        let room = size
            .map_or(MAX_HEROES, |size| usize::from(size) - 1)
            .min(MAX_HEROES);
        if most > room {
            self.report(
                place,
                format!("has {most} heroes, but there is room for {room}"),
            );
        }
    }

    fn hero(&mut self, node: Node) -> Option<HeroSetup> {
        let mut fields = self.object(node)?;
        if !fields.left.contains_key("hero") && !fields.left.contains_key("profession") {
            self.report(&fields.place, "needs `hero` or `profession`");
        }
        let heroes = self.maybe(&mut fields, "hero", |r, node| {
            if node.value.is_array() {
                r.some(node, Self::hero_name)
            } else {
                r.hero_name(node).map(|hero| vec![hero])
            }
        });
        let heroes = heroes.unwrap_or_default();
        let profession = self.maybe(&mut fields, "profession", Self::profession);
        let build_place = field(&fields.place, "build");
        let build = self.maybe(&mut fields, "build", Self::build);
        let behaviour = self.maybe(&mut fields, "behaviour", |r, node| {
            r.one_of(node, &BEHAVIOURS)
        });
        let disabled_skills = self.maybe(&mut fields, "disabled_skills", |r, node| {
            if node.value == "all" {
                Some(SkillSlot::all().collect())
            } else {
                r.list(node, Self::slot)
            }
        });
        let with = self.maybe(&mut fields, "with", Self::profession);
        self.finish(fields);
        if let Some(build) = &build {
            for hero in &heroes {
                // Mercenary heroes can be anything, and so can Razah: the player chooses it
                // Gemstones.au3: GEMSTONES_HERO_RAZAH_TEMPLATE is a build for a mesmer
                let fixed = hero.profession.filter(|_| hero.name != "RAZAH");
                if let Some(profession) = fixed {
                    self.check_build(&build_place, build, profession, hero.display_name);
                }
            }
            if let Some(profession) = profession {
                self.check_build(&build_place, build, profession, "`profession`");
            }
        }
        Some(HeroSetup {
            heroes,
            profession,
            build,
            behaviour,
            disabled_skills: disabled_skills.unwrap_or_default(),
            with,
        })
    }

    pub fn hero_name(&mut self, node: Node) -> Option<&'static Hero> {
        let place = node.place.clone();
        let name = self.text(node)?;
        let hero = heroes::by_name(&name);
        if hero.is_none() {
            self.report(&place, format!("there is no hero {name:?}"));
        }
        hero
    }
}

/// Why a field cannot be in a bot that starts where the player stands.
fn needs_outpost(name: &str) -> &'static str {
    match name {
        "party.team" => {
            "must be \"keep\" if `start` is \"here\": heroes can only join in an outpost"
        }
        _ => "is only possible with an outpost as `start`",
    }
}

/// Objects are changed field by field. Anything else, lists too, is replaced.
fn merge(base: &mut Map<String, Value>, changes: Map<String, Value>) {
    for (name, change) in changes {
        match (base.get_mut(&name), change) {
            (Some(Value::Object(base)), Value::Object(change)) => merge(base, change),
            (_, change) => {
                base.insert(name, change);
            }
        }
    }
}
