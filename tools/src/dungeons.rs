//! Turns the dungeons of BotsHub into bots, and the bots that buy materials.
//!
//! As in [`vanquishes`](crate::vanquishes), everything with a number comes from the source, and a statement that is not known here
//! is an error. The dungeons have loops that begin again after a wipe. The player of the JSON bots does that by itself, so each
//! loop is gone through once.

use std::collections::{BTreeMap, HashMap};

use serde_json::json;

use crate::autoit::{self, Statement};
use crate::vanquishes::{
    Constants, MINUTE, SECOND, add_constants, calculate, field, id, number, registered,
};

struct Dungeon {
    /// In `src/missions`.
    source: &'static str,
    /// The function that BotsHub starts.
    farm: &'static str,
    /// Those with the way, in their order.
    functions: &'static [&'static str],
    /// In `bots`.
    file: &'static str,
    name: &'static str,
    description: &'static str,
    /// Of most fights in it.
    range: &'static str,
    /// The original stops without the quest.
    needs_quest: bool,
    /// More fields before the actions. Each build in it has to be in the source.
    fields: &'static [&'static str],
    /// Beginnings of statements that need no action, and why.
    left_out: &'static [(&'static str, &'static str)],
}

const KEEP: &str = r#""party": {"team": "keep"}"#;

const DUNGEONS: [Dungeon; 4] = [
    Dungeon {
        source: "Deldrimor",
        farm: "DeldrimorFarm",
        functions: &[
            "SetupDeldrimorTitleFarm",
            "MoveToLairSnowman",
            "FarmLairSnowman",
        ],
        file: "titles/deldrimor.json",
        name: "Deldrimor",
        description: "Clears the Secret Lair of the Snowmen again and again for the Deldrimor title. You must have the four \
            map pieces, and have finished the dungeon by hand once before. Needs good heroes, best with two healers, and a build \
            with range, so that you do not pull more groups than you want. Takes 10 to 15 minutes in normal mode. Keys \
            have to be on in your loot settings.",
        range: "$WIDE_PLAYER_AGGRO_RANGE",
        needs_quest: true,
        fields: &[KEEP],
        left_out: &[],
    },
    Dungeon {
        source: "TunnelsOfTheForsaken",
        farm: "TunnelsOfTheForsakenFarm",
        functions: &[
            "RunToTunnels",
            "ClearTunnelsOfTheForsakenFloor1",
            "ClearTunnelsOfTheForsakenFloor2",
            "ClearTunnelsOfTheForsakenFloor3",
        ],
        file: "missions/tunnels_of_the_forsaken.json",
        name: "Tunnels of the Forsaken",
        description: "Clears the three floors of the dungeon with its quest The Dreamer and the Zealot, and opens the chest at \
            the end. Needs good heroes, and a build with range, so that you do not pull more groups than you want in the crowded \
            rooms. Takes about 32 minutes in normal mode, and 41 in hard mode with consets.",
        range: "$PLAYER_AGGRO_RANGE",
        needs_quest: false,
        fields: &[KEEP],
        left_out: &[],
    },
    Dungeon {
        source: "TunnelsOfTheForsakenCustom",
        farm: "TunnelsOfTheForsakenCustomFarm",
        functions: &[
            "RunToTunnelsCustom",
            "ClearTunnelsForsakenCustomFloor1",
            "ClearTunnelsForsakenCustomFloor2",
            "ClearTunnelsForsakenCustomFloor3",
        ],
        file: "missions/tunnels_of_the_forsaken_custom.json",
        name: "Tunnels of the Forsaken, small team",
        description: "The same as Tunnels of the Forsaken, for a monk with three heroes and fixed builds.",
        range: "$PLAYER_AGGRO_RANGE",
        needs_quest: false,
        fields: &[
            r#""player": [
		{"profession": "monk", "build": "OwIT4Y4YZaX8zotc3wVE3QWi2AA"}
	]"#,
            r#""party": {
		"team": "bot",
		"heroes": [
			{"hero": "Gwen", "build": "OQhkAoC8AGKjbTDwBMd40MAR4iB"},
			{"hero": "Olias", "build": "OAhjQoGYIP3hq61TaO5EeDzxJ"},
			{"hero": "Xandra", "build": "OAOjAyhDJPYTnp17xFOhmtkLGA"}
		]
	}"#,
        ],
        left_out: &[],
    },
    Dungeon {
        source: "Voltaic",
        farm: "VoltaicFarm",
        functions: &["GoToVerdantCascades", "VoltaicFarmLoop"],
        file: "missions/voltaic.json",
        name: "Voltaic",
        description: "Kills Justicar Thommis in Slavers' Exile for the voltaic spear, with your own party. You must have \
            completed the story of Eye of the North once. Needs a strong team of seven heroes, one of them with Frozen Soil, and \
            a build that works when its skills are simply used from 1 to 8. Takes about 15 minutes in normal mode. Not tested in \
            hard mode.",
        range: "$VS_AGGRO_RANGE",
        needs_quest: false,
        fields: &[
            r#""title": "asura""#,
            KEEP,
            r#""variants": [
		{"name": "Armor of Salvation", "use": {"items": {"ARMOR_OF_SALVATION": "required"}}},
		{"name": "Essence of Celerity", "use": {"items": {"ESSENCE_OF_CELERITY": "required"}}},
		{"name": "Grail of Might", "use": {"items": {"GRAIL_OF_MIGHT": "required"}}}
	]"#,
        ],
        left_out: &[
            (
                "If Not $voltaic_no_builds_mode And",
                "only for the team of the original, where a hero does not use Frozen Soil before the dungeon",
            ),
            ("If $voltaic_consets_override <> '' Then", "the variants"),
            ("VoltaicUseVariantBoosts()", "the variants"),
        ],
    },
];

/// Statements that need no action, by their beginning.
const LEFT_OUT: [&str; 34] = [
    // Messages
    "Info(",
    "Warn(",
    // Limits, wipes and waiting to be revived are part of every run
    "AdlibRegister(",
    "AdlibUnRegister(",
    "ResetFailuresCounter()",
    "WaitUntilPartyAlive()",
    "If IsRunFailed() Then Return $FAIL",
    "Return",
    "ContinueLoop",
    "While Not IsRunFailed() And Not IsAgentInRange(",
    // Every run begins with the setup
    "SwitchToHardModeIfEnabled()",
    "If IsQuestReward(",
    "If IsQuestNotFound(",
    "If IsQuestActive(",
    "$snowman_farm_setup = ",
    "Else",
    "EndIf",
    // Part of `exit`
    "If GetMapID() <> $ID_",
    "Local $mapLoaded = False",
    "$mapLoaded = False",
    "$mapLoaded = WaitMapLoading(",
    "WaitMapLoading($ID_VERDANT_CASCADES,",
    "Local $portalTimer",
    "$portalTimer = TimerInit()",
    "Do",
    "Until ",
    // Part of `use`
    "ClearTarget()",
    // Not built: consumables against the death penalty
    "UseMoraleConsumableIfNeeded()",
    // Only read by the checks above
    "Local $agents = ",
    "Local $me = ",
    "Local $result = ",
    "CancelAllHeroes()",
    "WEnd",
    "Next",
];

/// Blocks for what goes wrong. They are skipped as a whole.
const FAILURES: [&str; 5] = [
    "If IsRunFailed() Then",
    "If IsPlayerDead() Then",
    "If TimerDiff($portalTimer) > 60000 Then",
    "If GetMapID() <> $ID_SLAVERS_EXILE Then",
    "If IsAgentInRange(GetMyAgent(), -17835, 12524, $RANGE_SPIRIT) Then",
];

/// The dungeons by their path in `bots`. `read` gives a file of BotsHub.
pub fn convert(
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut constants = constants(&read)?;
    let hub = read("BotsHub.au3")?;
    let mut files = BTreeMap::new();
    for dungeon in &DUNGEONS {
        let source = read(&format!("src/missions/{}.au3", dungeon.source))?;
        // Some use those of another one, as all of them are one program
        add_constants(&mut constants, &source);
        let text = bot(dungeon, &source, &hub, &constants)
            .map_err(|problem| format!("{}: {problem}", dungeon.source))?;
        files.insert(dungeon.file.to_owned(), text);
    }
    Ok(files)
}

fn constants(read: impl Fn(&str) -> Result<String, String>) -> Result<Constants, String> {
    let mut constants = HashMap::new();
    add_constants(&mut constants, &read("lib/GWA2_ID.au3")?);
    add_constants(&mut constants, &read("lib/Utils.au3")?);
    Ok(constants)
}

fn bot(
    dungeon: &Dungeon,
    source: &str,
    hub: &str,
    constants: &Constants,
) -> Result<String, String> {
    let (free_slots, duration) = registered(dungeon.farm, hub)?;
    if !source.contains("SwitchToHardModeIfEnabled()") {
        return Err("sets no mode".into());
    }
    let builds = dungeon.fields.iter().flat_map(|text| text.split('"'));
    for build in builds.skip_while(|text| *text != "build") {
        if build.len() > 20 && !source.contains(build) {
            return Err(format!("the build {build} is not in the source"));
        }
    }
    let mut way = Way::new(dungeon, source, constants)?;
    for function in dungeon.functions {
        way.function(function)?;
    }
    way.finish_pending();

    let mut lines = vec![
        field("format", "BotsHub bot"),
        field("version", 1),
        field("name", dungeon.name),
        field("category", "Missions"),
        field("description", dungeon.description),
        field("duration", number(calculate(duration, constants)? / MINUTE)),
    ];
    lines.extend(
        way.max_duration
            .map(|time| field("max_duration", number(time / MINUTE))),
    );
    lines.extend([
        field("free_slots", number(calculate(free_slots, constants)?)),
        field("start", &*way.start),
        field("mode", "user"),
        format!(
            "\"use\": {{{}, {}}}",
            field("conset", "allowed"),
            field("summoning_stone", "allowed")
        ),
        format!("\"fight\": {{{}}}", field("range", number(way.range))),
    ]);
    if !way.has_conset || !way.has_stone {
        return Err("uses other consumables than the others".into());
    }
    lines.extend(dungeon.fields.iter().map(|text| (*text).to_owned()));
    let actions = way.actions.join(",\n\t\t");
    lines.push(format!("\"actions\": [\n\t\t{actions}\n\t]"));
    Ok(format!("{{\n\t{}\n}}\n", lines.join(",\n\t")))
}

/// `[x, y]`
type Point = String;

/// What was found on the way through the functions.
struct Way<'a> {
    dungeon: &'a Dungeon,
    source: &'a str,
    constants: &'a Constants,
    range: f64,
    start: String,
    /// Where the player is after the actions until now.
    map: String,
    max_duration: Option<f64>,
    has_conset: bool,
    has_stone: bool,
    actions: Vec<String>,

    /// Inside a loop that leaves the map: where it leads to.
    leaving_to: Option<String>,
    /// That loop has its exit already.
    has_left: bool,
    /// The NPC of the next quest or reward.
    quest_npc: Option<Point>,
    /// Where the player looks for an object.
    last_point: Option<Point>,
    has_target: bool,

    // Not an action yet, because the next statement may belong to it. In this order
    walk: Vec<Point>,
    npc: Option<(Point, Vec<String>)>,
    /// In milliseconds.
    pause: f64,
}

/// Pauses up to this only give the game time to react, which the actions do by themselves.
const SHORT: f64 = 1000.0;

impl<'a> Way<'a> {
    fn new(
        dungeon: &'a Dungeon,
        source: &'a str,
        constants: &'a Constants,
    ) -> Result<Self, String> {
        Ok(Self {
            dungeon,
            source,
            constants,
            range: calculate(dungeon.range, constants)?,
            start: String::new(),
            map: String::new(),
            max_duration: None,
            has_conset: false,
            has_stone: false,
            actions: Vec::new(),
            leaving_to: None,
            has_left: false,
            quest_npc: None,
            last_point: None,
            has_target: false,
            walk: Vec::new(),
            npc: None,
            pause: 0.0,
        })
    }

    fn function(&mut self, name: &str) -> Result<(), String> {
        let statements = autoit::function(self.source, name)
            .ok_or_else(|| format!("there is no function {name}"))?;
        self.block(&statements)
    }

    fn block(&mut self, statements: &[Statement]) -> Result<(), String> {
        let mut rest = statements;
        while let [statement, after @ ..] = rest {
            let used = self.statement(&statement.text, after);
            let used = used.map_err(|problem| format!("line {}: {problem}", statement.line))?;
            rest = after.get(used..).unwrap_or_default();
        }
        Ok(())
    }

    /// Gives how many of the statements after it belong to it.
    fn statement(&mut self, text: &str, after: &[Statement]) -> Result<usize, String> {
        if FAILURES.contains(&text) {
            return end_of_block(after);
        }
        if let Some(times) = text.strip_prefix("For $i = ") {
            let (first, last) = times.split_once(" To ").ok_or("an unknown loop")?;
            let first: u32 = first.parse().map_err(|_| "an unknown loop")?;
            let last: u32 = last.parse().map_err(|_| "an unknown loop")?;
            let end = after.iter().position(|statement| statement.text == "Next");
            let end = end.ok_or("Next is missing")?;
            for _ in first..=last {
                self.block(&after[..end])?;
            }
            return Ok(end + 1);
        }
        if text == "While Not $mapLoaded" {
            let end = after.iter().position(|statement| statement.text == "WEnd");
            let mut inside = after[..end.ok_or("WEnd is missing")?].iter();
            let loading = "$mapLoaded = WaitMapLoading(";
            let map = inside.find_map(|statement| statement.text.strip_prefix(loading));
            let map = map.and_then(|text| text.strip_suffix(')'));
            self.leaving_to = Some(id(map.ok_or("waits for no map")?)?);
            return Ok(0);
        }
        let waits = [
            ("While GetMapID() <> ", ""),
            ("While Not WaitMapLoading(", ")"),
        ];
        for (before, behind) in waits {
            if let Some(map) = text
                .strip_prefix(before)
                .and_then(|text| text.strip_suffix(behind))
            {
                self.leaving_to = Some(id(map)?);
                return Ok(0);
            }
        }
        // The next part of the map has the same ID, so only the place shows it
        if text.starts_with("While IsAgentInRange(GetMyAgent(), ") {
            self.leaving_to = Some(self.map.clone());
            return Ok(0);
        }
        if text == "WEnd" {
            if std::mem::take(&mut self.has_left) {
                self.leaving_to = None;
            } else if self.leaving_to.is_some() {
                // The way itself leads out
                let at = self.walk.pop().ok_or("a loop that leads nowhere")?;
                self.exit(at)?;
                self.has_left = false;
                self.leaving_to = None;
            }
            return Ok(0);
        }
        if let Some(limit) = text.strip_prefix("If CheckStuck(") {
            let limit = limit.strip_suffix(") == $FAIL Then Return $FAIL");
            let limit = limit.and_then(|arguments| autoit::split(arguments).last().copied());
            let limit = limit.ok_or("a time limit that is not known")?;
            self.max_duration = Some(calculate(limit, self.constants)?);
            return Ok(0);
        }
        if text == "If IsHardmodeEnabled() Then UseConset()" || text == "UseConset()" {
            self.has_conset = true;
            return Ok(0);
        }
        if let Some((_, npc)) = text.split_once(" = GetNearestNPCToCoords(")
            && text.starts_with("Local $quest")
        {
            let point = npc.strip_suffix(')').map(autoit::split);
            let [x, y] = point.unwrap_or_default()[..] else {
                return Err("an NPC that is not known".into());
            };
            self.quest_npc = Some(self.point(x, y)?);
            return Ok(0);
        }
        let left_out = self.dungeon.left_out.iter().map(|(text, _)| *text);
        if left_out.chain(LEFT_OUT).any(|other| {
            // Those that are whole must not hide longer ones
            match other.ends_with(|c: char| c.is_alphanumeric() || c == ')') {
                true => text == other || text.starts_with(&format!("{other} ")),
                false => text.starts_with(other),
            }
        }) {
            return Ok(0);
        }
        let unknown = || format!("unknown statement: {text}");
        // Of the conset that no variant replaces
        if text == "ElseIf IsHardmodeEnabled() Then" {
            return Ok(0);
        }
        let (name, arguments) = autoit::call(text).ok_or_else(unknown)?;
        self.call(name, &arguments)?.ok_or_else(unknown)?;
        Ok(0)
    }

    /// The inner `None` stands for a call that is not known.
    fn call(&mut self, name: &str, arguments: &[&str]) -> Result<Option<()>, String> {
        match (name, arguments) {
            ("TravelToOutpost" | "DistrictTravel", [map, "$district_name"]) => {
                let map = id(map)?;
                if self.start.is_empty() {
                    self.start.clone_from(&map);
                } else if self.map != map {
                    self.finish_pending();
                    self.act("travel", [field("map", &*map)]);
                }
                self.map = map;
            }
            ("AbandonQuest", [quest]) => {
                self.finish_pending();
                self.act("abandon", [field("quest", quest_name(quest)?)]);
            }
            ("UseSummoningStone", []) => self.has_stone = true,

            ("MoveTo", [x, y]) => {
                if self.npc.is_some() || self.pause > 0.0 {
                    self.finish_pending();
                }
                let point = self.point(x, y)?;
                self.last_point = Some(point.clone());
                // Loops go to the same point again
                if self.walk.last() != Some(&point) {
                    self.walk.push(point);
                }
            }
            // To another side of the chest each time. `use` goes to the chest itself
            ("MoveRadial", [x, y, _]) => {
                self.finish_pending();
                self.last_point = Some(self.point(x, y)?);
            }
            ("Move", [x, y]) => {
                let at = self.point(x, y)?;
                self.exit(at)?;
            }
            // Time for the map to change, part of `exit`
            ("Sleep" | "RandomSleep", [_]) if self.leaving_to.is_some() => {}
            ("Sleep" | "RandomSleep", [time]) => {
                let time = calculate(time, self.constants)?;
                if time > SHORT {
                    self.pause += time;
                }
            }

            (
                "MoveAggroAndKillInRange" | "FlagMoveAggroAndKillInRange",
                [x, y, note, range @ ..],
            ) => {
                self.finish_pending();
                let mut fields = Vec::new();
                let note = autoit::texts(note).concat();
                // Only counted
                if note.parse::<u32>().is_err() {
                    fields.push(field("note", note));
                }
                fields.push(format!("\"at\": {}", self.point(x, y)?));
                let range = match range {
                    [] => "$WIDE_PLAYER_AGGRO_RANGE",
                    [range] => range,
                    _ => return Ok(None),
                };
                let range = calculate(range, self.constants)?;
                if range != self.range {
                    fields.push(field("range", number(range)));
                }
                if name.starts_with("Flag") {
                    fields.push(field("flag_heroes", true));
                }
                self.act("clear", fields);
            }

            ("GoToNPC", [npc]) => match autoit::call(npc) {
                Some(("GetNearestNPCToCoords", at)) if at.len() == 2 => {
                    let at = self.point(at[0], at[1])?;
                    self.finish_pending();
                    self.npc = Some((at, Vec::new()));
                }
                _ => return Ok(None),
            },
            ("Dialog", [dialog]) => {
                let (_, dialogs) = self.npc.as_mut().ok_or("a dialog without an NPC")?;
                dialogs.push((*dialog).to_owned());
                // `talk` waits for the dialog by itself
                self.pause = 0.0;
            }
            // After a talk, outside of a loop
            ("WaitMapLoading", [map, _, _]) => {
                let (at, dialogs) = self.npc.take().ok_or("waits for a map without a talk")?;
                self.pause = 0.0;
                self.finish_pending();
                self.talk("Entering", &at, &dialogs, &[]);
                self.map = id(map)?;
                let map = field("map", &*self.map);
                self.act("wait_map", [map]);
            }
            ("TakeQuest" | "TakeQuestReward", [_, quest, dialog]) => {
                self.finish_pending();
                let at = self.quest_npc.clone().ok_or("a quest without an NPC")?;
                let dialog = match dialog.strip_prefix('$') {
                    Some(name) => self.text_constant(name)?,
                    None => (*dialog).to_owned(),
                };
                quest_name(quest)?;
                let note = match name {
                    "TakeQuest" => "Taking the quest",
                    _ => "Taking the reward",
                };
                let mut more = vec![field("skip_if_done", true)];
                if !self.dungeon.needs_quest {
                    more.push(field("optional", true));
                }
                self.talk(note, &at, &[dialog], &more);
            }

            ("TargetNearestItem", []) => {
                self.finish_pending();
                self.has_target = true;
            }
            ("ActionInteract", []) => {
                self.pause = 0.0;
                // Pressed twice to be sure
                if std::mem::take(&mut self.has_target) {
                    let at = self.last_point.clone().ok_or("uses something nowhere")?;
                    // The original does not look whether something is there. An open door may be gone
                    let fields = [
                        format!("\"at\": {at}"),
                        field("run", true),
                        field("optional", true),
                    ];
                    self.act("use", fields);
                }
            }
            ("PickUpItems", []) => {
                self.finish_pending();
                self.act("loot", []);
            }
            // Only looks whether it is there
            ("PickUpElementalKeystone" | "TFCPickUpElementalKeystone", []) => {
                self.finish_pending();
                let model = "$ID_TUNNELS_ELEMENTAL_KEYSTONE";
                let model = number(calculate(model, self.constants)?);
                let fields = [
                    field("note", "Elemental Keystone"),
                    field("model", model),
                    field("seconds", 1),
                    field("optional", true),
                ];
                self.act("loot", fields);
            }
            _ => return Ok(None),
        }
        Ok(Some(()))
    }

    fn exit(&mut self, at: Point) -> Result<(), String> {
        let map = self.leaving_to.clone().filter(|_| !self.has_left);
        let map = map.ok_or("walks without waiting inside of a map")?;
        self.finish_pending();
        let mut fields = vec![format!("\"at\": {at}"), field("map", &*map)];
        if map == self.map {
            fields.push(field("part", true));
        }
        self.act("exit", fields);
        self.has_left = true;
        self.map = map;
        Ok(())
    }

    fn act(&mut self, name: &str, fields: impl IntoIterator<Item = String>) {
        let mut all = vec![field("do", name)];
        all.extend(fields);
        self.actions.push(format!("{{{}}}", all.join(", ")));
    }

    fn talk(&mut self, note: &str, at: &Point, dialogs: &[String], more: &[String]) {
        let mut fields = vec![field("note", note), format!("\"at\": {at}")];
        if !dialogs.is_empty() {
            let dialogs: Vec<_> = dialogs.iter().map(|d| json!(d).to_string()).collect();
            fields.push(format!("\"dialogs\": [{}]", dialogs.join(", ")));
        }
        fields.extend_from_slice(more);
        self.act("talk", fields);
    }

    fn finish_pending(&mut self) {
        let walk = std::mem::take(&mut self.walk);
        if !walk.is_empty() {
            self.act("run", [format!("\"points\": [{}]", walk.join(", "))]);
        }
        if let Some((at, dialogs)) = self.npc.take() {
            // The original goes on without having reached it
            self.talk("Blessing", &at, &dialogs, &[field("optional", true)]);
        }
        let pause = std::mem::take(&mut self.pause);
        if pause > 0.0 {
            self.act("wait", [field("seconds", number(pause / SECOND))]);
        }
    }

    fn point(&self, x: &str, y: &str) -> Result<Point, String> {
        let x = number(calculate(x, self.constants)?);
        let y = number(calculate(y, self.constants)?);
        Ok(format!("[{x}, {y}]"))
    }

    /// The value of a constant as it is written in the file.
    fn text_constant(&self, name: &str) -> Result<String, String> {
        let begin = format!("Global Const ${name} = ");
        let mut values = self.source.lines().filter_map(|l| l.strip_prefix(&*begin));
        let value = values.next().map(|value| value.trim().to_owned());
        value.ok_or_else(|| format!("there is no constant {name}"))
    }
}

fn quest_name(constant: &str) -> Result<String, String> {
    let name = id(constant)?;
    let name = name.strip_prefix("QUEST_").map(str::to_owned);
    name.ok_or_else(|| format!("not a quest: {constant}"))
}

/// How many statements a skipped `If` has, with the blocks in it.
fn end_of_block(after: &[Statement]) -> Result<usize, String> {
    let mut depth = 1;
    for (index, statement) in after.iter().enumerate() {
        let text = &*statement.text;
        if text.starts_with("If ") && text.ends_with(" Then") {
            depth += 1;
        } else if text == "EndIf" {
            depth -= 1;
        }
        if depth == 0 {
            return Ok(index + 1);
        }
    }
    Err("EndIf is missing".into())
}

struct Buyer {
    /// In `src/utilities`.
    source: &'static str,
    file: &'static str,
    name: &'static str,
    /// As in a sentence.
    materials: &'static str,
}

const BUYERS: [Buyer; 6] = [
    Buyer {
        source: "BoneBuyer",
        file: "utilities/buy_bones.json",
        name: "Buy Bones",
        materials: "bones",
    },
    Buyer {
        source: "DustBuyer",
        file: "utilities/buy_dust.json",
        name: "Buy Glittering Dust",
        materials: "piles of glittering dust",
    },
    Buyer {
        source: "FeatherBuyer",
        file: "utilities/buy_feathers.json",
        name: "Buy Feathers",
        materials: "feathers",
    },
    Buyer {
        source: "GraniteBuyer",
        file: "utilities/buy_granite.json",
        name: "Buy Granite",
        materials: "granite slabs",
    },
    Buyer {
        source: "IronBuyer",
        file: "utilities/buy_iron.json",
        name: "Buy Iron",
        materials: "iron ingots",
    },
    Buyer {
        source: "BuyAll",
        file: "utilities/buy_all.json",
        name: "Buy Iron, Bones and Dust",
        materials: "iron ingots, bones and piles of glittering dust",
    },
];

/// The bots that buy materials, by their path in `bots`.
pub fn convert_buyers(
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let hub = read("BotsHub.au3")?;
    let mut purchases = Vec::new();
    for buyer in &BUYERS {
        let source = read(&format!("src/utilities/{}.au3", buyer.source))?;
        let bought = Bought::read(&source).map_err(|e| format!("{}: {e}", buyer.source))?;
        purchases.push((buyer, bought));
    }
    // What the original takes along for each material on its own
    let alone: HashMap<String, f64> = purchases
        .iter()
        .filter_map(|(_, bought)| match &bought.materials[..] {
            [material] => Some((material.clone(), bought.gold)),
            _ => None,
        })
        .collect();
    let mut files = BTreeMap::new();
    for (buyer, bought) in &purchases {
        let text = buyer_text(buyer, bought, &alone, &hub);
        let text = text.map_err(|e| format!("{}: {e}", buyer.source))?;
        files.insert(buyer.file.to_owned(), text);
    }
    Ok(files)
}

/// What the file of a buyer says.
struct Bought {
    start: String,
    farm: String,
    materials: Vec<String>,
    /// Of each.
    amount: f64,
    /// Of all together.
    gold: f64,
    constants: Constants,
}

impl Bought {
    fn read(source: &str) -> Result<Self, String> {
        let mut constants = Constants::new();
        add_constants(&mut constants, source);
        let value = |ending: &str| {
            let mut found = constants.iter().filter(|(name, _)| name.ends_with(ending));
            let value = found.next().map(|(_, value)| *value);
            value.ok_or_else(|| format!("there is no constant {ending}"))
        };
        let functions = source.lines().filter_map(|line| line.strip_prefix("Func "));
        let farm = functions
            .filter_map(|line| line.strip_suffix("()"))
            .next()
            .ok_or("has no function")?;
        let statements = autoit::function(source, farm).ok_or("has no function")?;
        let mut materials = Vec::new();
        let mut start = None;
        let mut loops = 0;
        for statement in &statements {
            match autoit::call(&statement.text) {
                Some(("TravelToOutpost", arguments)) => start = Some(id(arguments[0])?),
                Some(("TraderRequest", arguments)) => materials.push(id(arguments[0])?),
                _ => {}
            }
            loops += u32::from(statement.text.starts_with("For $i = 1 To "));
        }
        if materials.is_empty() || loops as usize != materials.len() {
            return Err("does not buy each material in a loop of its own".into());
        }
        Ok(Self {
            start: start.ok_or("travels nowhere")?,
            farm: farm.to_owned(),
            materials,
            amount: value("_BATCH_SIZE")? * value("_BATCHES")?,
            gold: value("_GOLD_WITHDRAW")?,
            constants,
        })
    }
}

fn buyer_text(
    buyer: &Buyer,
    bought: &Bought,
    alone: &HashMap<String, f64>,
    hub: &str,
) -> Result<String, String> {
    let (_, duration) = registered(&bought.farm, hub)?;
    let duration = calculate(duration, &bought.constants)? / MINUTE;
    // Several share the gold in the ratio of what each of them needs on its own
    let shares = bought.materials.iter().map(|material| {
        let gold = alone.get(material).copied();
        gold.ok_or_else(|| format!("nobody buys {material} alone"))
    });
    let shares = shares.collect::<Result<Vec<_>, _>>()?;
    let sum: f64 = shares.iter().sum();
    let actions = bought
        .materials
        .iter()
        .zip(shares)
        .map(|(material, share)| {
            let fields = [
                field("do", "buy"),
                field("material", &**material),
                field("amount", number(bought.amount)),
                field("gold", number((bought.gold * share / sum).floor())),
            ];
            format!("{{{}}}", fields.join(", "))
        });
    let actions: Vec<_> = actions.collect();
    let each = if actions.len() > 1 { " of each" } else { "" };
    let description = format!(
        "SPENDS YOUR GOLD. Buys {} in Eye of the North until you carry {}{each}. Takes up to {} gold out of your storage chest, \
         and puts back what is left. Needs {} free inventory slots. The {} stay in your bags. Stops when the gold is spent or \
         the bags are full, and buys nothing if you have them already.",
        buyer.materials,
        bought.amount,
        bought.gold,
        // Stacks of 250
        (bought.amount / 250.0).ceil() * actions.len() as f64,
        buyer.materials,
    );
    let lines = [
        field("format", "BotsHub bot"),
        field("version", 1),
        field("name", buyer.name),
        field("category", "Utilities"),
        field("description", description),
        field("duration", number(duration)),
        // The bags are left alone: `buy` looks for room itself
        field("free_slots", 0),
        field("start", &*bought.start),
        r#""party": {"team": "keep"}"#.to_owned(),
        format!("\"actions\": [\n\t\t{}\n\t]", actions.join(",\n\t\t")),
    ];
    Ok(format!("{{\n\t{}\n}}\n", lines.join(",\n\t")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUNGEON: Dungeon = Dungeon {
        source: "Test",
        farm: "Farm",
        functions: &["Farm"],
        file: "",
        name: "",
        description: "",
        range: "$PLAYER_AGGRO_RANGE",
        needs_quest: false,
        fields: &[],
        left_out: &[],
    };

    fn actions(statements: &str) -> Result<Vec<String>, String> {
        let source = format!(
            "Func Farm()\nTravelToOutpost($ID_Cavalon, $district_name)\n{statements}\nEndFunc"
        );
        let mut constants = Constants::new();
        constants.insert("PLAYER_AGGRO_RANGE".into(), 1185.0);
        constants.insert("WIDE_PLAYER_AGGRO_RANGE".into(), 1500.0);
        let mut way = Way::new(&DUNGEON, &source, &constants)?;
        way.function("Farm")?;
        way.finish_pending();
        Ok(way.actions)
    }

    #[test]
    fn a_loop_that_waits_for_a_map_is_one_exit() {
        let own_exit = "While Not $mapLoaded\nMoveTo(1, 2)\nMove(3, 4)\nRandomSleep(2000)
            $mapLoaded = WaitMapLoading($ID_The_Breach)\nWEnd\nSleep(3000)";
        let expected = [
            r#"{"do": "run", "points": [[1, 2]]}"#,
            r#"{"do": "exit", "at": [3, 4], "map": "THE_BREACH"}"#,
            r#"{"do": "wait", "seconds": 3}"#,
        ];
        assert_eq!(actions(own_exit).unwrap(), expected);
        // The point on the way is in the exit already
        let on_the_way = own_exit.replace("\nMove(3, 4)", "");
        let expected = [
            r#"{"do": "exit", "at": [1, 2], "map": "THE_BREACH"}"#,
            expected[2],
        ];
        assert_eq!(actions(&on_the_way).unwrap(), expected);
    }

    #[test]
    fn a_loop_that_looks_where_the_player_is_leads_into_another_part() {
        let found = actions(
            "MoveTo(1, 2)
            While IsAgentInRange(GetMyAgent(), 1, 2, $RANGE_SPIRIT)
                If IsRunFailed() Then
                    MoveTo(5, 6)
                    If IsRunFailed() Then
                        MoveTo(7, 8)
                    EndIf
                EndIf
                Move(3, 4)
                Sleep(250)
            WEnd",
        );
        let expected = [
            r#"{"do": "run", "points": [[1, 2]]}"#,
            r#"{"do": "exit", "at": [3, 4], "map": "CAVALON", "part": true}"#,
        ];
        assert_eq!(found.unwrap(), expected);
    }

    #[test]
    fn chests_are_used_and_emptied_as_often_as_in_the_original() {
        let found = actions(
            "For $i = 1 To 2\nMoveTo(1, 2)\nTargetNearestItem()\nSleep(1500)\nActionInteract()
            RandomSleep(500)\nActionInteract()\nRandomSleep(2500)\nPickUpItems()\nNext",
        );
        let once = [
            r#"{"do": "run", "points": [[1, 2]]}"#,
            r#"{"do": "use", "at": [1, 2], "run": true, "optional": true}"#,
            r#"{"do": "wait", "seconds": 2.5}"#,
            r#"{"do": "loot"}"#,
        ];
        assert_eq!(found.unwrap(), [once, once].concat());
    }

    #[test]
    fn nothing_unknown_is_left_out_without_notice() {
        for statement in [
            "CommandAll(1, 2)",
            "ReturnToOutpost()",
            "If IsPlayerDead() Then Return $FAIL",
            "Move(1, 2)",
            "Dialog(0x84)",
        ] {
            let problem = actions(statement).unwrap_err();
            assert!(problem.starts_with("line 3: "), "{statement}: {problem}");
        }
    }
}
