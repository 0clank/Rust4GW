//! Turns the fixed vanquishes of BotsHub into bots, and the other bots that only walk a route and kill what is on it.
//!
//! Everything but name and description comes from the source: the functions of a bot are gone through statement by
//! statement. A statement that is not known here is an error, so that nothing of the original is lost without notice.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use crate::autoit::{self, Statement};

struct Original {
    /// In `src`.
    source: &'static str,
    /// The function that BotsHub starts.
    function: &'static str,
    /// In `bots`.
    file: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    /// Function, statement in it, and why it has no action. For what only makes sense in the original.
    left_out: &'static [(&'static str, &'static str, &'static str)],
}

const RETURN_WITH_THE_PORTAL: &str = "walks through the exit and back once, so that the next runs begin next to it. This player travels to the outpost each time";

/// Bots that have no foes to vanquish, but a route.
const ROUTES: [Original; 3] = [
    Original {
        source: "farms/Lightbringer.au3",
        function: "LightbringerFarm",
        file: "titles/lightbringer.json",
        name: "Lightbringer",
        category: "Farms",
        description: "Clears a part of The Mirror of Lyss for the Lightbringer title, taking the blessing first. Needs a full \
            hero team that clears hard mode easily. Your own build should work when its skills are simply used from 1 to 8, \
            without combos.",
        left_out: &[
            (
                "LightbringerFarmSetup",
                "GoToMirrorOfLyss()",
                RETURN_WITH_THE_PORTAL,
            ),
            (
                "LightbringerFarmSetup",
                "Move(-19350, -16900)",
                RETURN_WITH_THE_PORTAL,
            ),
            (
                "LightbringerFarmSetup",
                "RandomSleep(5000)",
                RETURN_WITH_THE_PORTAL,
            ),
        ],
    },
    Original {
        source: "missions/NexusChallenge.au3",
        function: "NexusChallengeFarm",
        file: "missions/nexus_challenge.json",
        name: "Nexus Challenge",
        category: "Missions",
        description: "Plays the challenge mission The Shadow Nexus in normal mode for the mysterious armor pieces: two rounds \
            around its nine groups. Before you start, put together a party of 4. Your own build should work when its skills are \
            simply used from 1 to 8, without combos.",
        left_out: &[],
    },
    Original {
        source: "missions/SunspearArmor.au3",
        function: "SunspearArmorFarm",
        file: "missions/sunspear_armor.json",
        name: "Sunspear Armor",
        category: "Missions",
        description: "Plays the challenge mission Dajkah Inlet for the sunspear armor pieces: kills its five lords. Needs a \
            full hero team. Your own build should work when its skills are simply used from 1 to 8, without combos.",
        left_out: &[(
            "SunspearArmorClean",
            "RandomSleep(500)",
            "a pause at the very end",
        )],
    },
];

const VANQUISHES: [Original; 7] = [
    Original {
        source: "vanquishes/LuxonMountQinkai.au3",
        function: "LuxonMountQinkaiFarm",
        file: "vanquishes/mount_qinkai.json",
        name: "Mount Qinkai",
        category: "Vanquish",
        description: "Vanquishes Mount Qinkai for Luxon points. Needs a full hero team that clears hard mode easily. Your own \
            build should work when its skills are simply used from 1 to 8, without combos.",
        left_out: &[],
    },
    Original {
        source: "vanquishes/LuxonSilentSurf.au3",
        function: "LuxonSilentSurfFarm",
        file: "vanquishes/silent_surf.json",
        name: "Silent Surf",
        category: "Vanquish",
        description: "Vanquishes Silent Surf for Luxon points. Needs a full hero team that clears hard mode easily. Your own \
            build should work when its skills are simply used from 1 to 8, without combos.",
        left_out: &[],
    },
    Original {
        source: "vanquishes/KurzickDrazach.au3",
        function: "KurzickDrazachFarm",
        file: "vanquishes/drazach_thicket.json",
        name: "Drazach Thicket",
        category: "Vanquish",
        description: "Vanquishes Drazach Thicket for Kurzick points, as a shorter alternative to Ferndale. Needs a full hero \
            team that clears hard mode easily. Your own build should work when its skills are simply used from 1 to 8, without \
            combos. Now and then a few foes are missed, and the run counts as failed.",
        left_out: &[],
    },
    Original {
        source: "vanquishes/KurzickFerndale.au3",
        function: "KurzickFerndaleFarm",
        file: "vanquishes/ferndale.json",
        name: "Ferndale",
        category: "Vanquish",
        description: "Vanquishes Ferndale for Kurzick points. Needs a full hero team that clears hard mode easily. Your own \
            build should work when its skills are simply used from 1 to 8, without combos. Always walks the whole route, even if \
            the last foe dies earlier. Now and then a few foes are missed, and the run counts as failed.",
        left_out: &[],
    },
    Original {
        source: "vanquishes/Asuran.au3",
        function: "AsuranTitleFarm",
        file: "vanquishes/magus_stones.json",
        name: "Magus Stones",
        category: "Vanquish",
        description: "Vanquishes Magus Stones for the Asura title, taking the blessings on the way. Needs a strong hero team.",
        left_out: &[],
    },
    Original {
        source: "vanquishes/Norn.au3",
        function: "NornTitleFarm",
        file: "vanquishes/varajar_fells.json",
        name: "Varajar Fells",
        category: "Vanquish",
        description: "Vanquishes Varajar Fells for the Norn title, taking the blessings on the way. Needs a strong hero team.",
        left_out: &[],
    },
    Original {
        source: "vanquishes/Vanguard.au3",
        function: "VanguardTitleFarm",
        file: "vanquishes/dalada_uplands.json",
        name: "Dalada Uplands",
        category: "Vanquish",
        description: "Vanquishes Dalada Uplands for the Ebon Vanguard title, taking the blessings on the way. Needs a strong \
            hero team.",
        left_out: &[],
    },
];

/// The vanquishes by their path in `bots`. `read` gives a file of BotsHub.
pub fn convert(
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    convert_all(&VANQUISHES, read)
}

/// The other bots by their path in `bots`.
pub fn convert_routes(
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    convert_all(&ROUTES, read)
}

fn convert_all(
    originals: &[Original],
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut constants = HashMap::new();
    add_constants(&mut constants, &read("lib/GWA2_ID.au3")?);
    add_constants(&mut constants, &read("lib/Utils.au3")?);
    let hub = read("BotsHub.au3")?;
    let mut files = BTreeMap::new();
    for original in originals {
        let source = read(&format!("src/{}", original.source))?;
        let mut constants = constants.clone();
        add_constants(&mut constants, &source);
        let text = bot(original, &source, &hub, &constants)
            .map_err(|problem| format!("{}: {problem}", original.source))?;
        files.insert(original.file.to_owned(), text);
    }
    Ok(files)
}

pub(crate) type Constants = HashMap<String, f64>;

/// Those whose value can be worked out. A line may declare several.
pub(crate) fn add_constants(constants: &mut Constants, source: &str) {
    for statement in autoit::statements(source) {
        let Some(list) = statement.text.strip_prefix("Global Const ") else {
            continue;
        };
        for declaration in autoit::split(list) {
            if let Some((name, value)) = declaration.split_once('=')
                && let Some(name) = name.trim().strip_prefix('$')
                && let Ok(value) = calculate(value, constants)
            {
                constants.insert(name.to_ascii_uppercase(), value);
            }
        }
    }
}

/// Works out sums of products, such as `2 * $RANGE_COMPASS` or `$RANGE_SPIRIT + 500`.
pub(crate) fn calculate(text: &str, constants: &Constants) -> Result<f64, String> {
    let factor = |text: &str| {
        let text = text.trim();
        let value = match text.strip_prefix('$') {
            Some(name) => constants.get(&name.to_ascii_uppercase()).copied(),
            None => text.parse().ok(),
        };
        value.ok_or_else(|| format!("the value of {text:?} is not known"))
    };
    let product = |text: &str| text.split('*').map(factor).product::<Result<f64, _>>();
    // With spaces: without them it is the sign of a number
    let text = text.replace(" - ", " + -1 * ");
    text.split(" + ").map(product).sum()
}

fn bot(
    original: &Original,
    source: &str,
    hub: &str,
    constants: &Constants,
) -> Result<String, String> {
    let (free_slots, duration) = registered(original.function, hub)?;
    let mut run = Run::new(source, constants);
    run.left_out = original.left_out;
    run.function(original.function)?;
    run.finish_pending();
    run.check()?;

    let mut lines = vec![
        field("format", "BotsHub bot"),
        field("version", 1),
        field("name", original.name),
        field("category", original.category),
        field("description", original.description),
        field("duration", number(calculate(duration, constants)? / MINUTE)),
    ];
    lines.extend(
        run.max_duration
            .map(|time| field("max_duration", number(time / MINUTE))),
    );
    lines.extend([
        field("free_slots", number(calculate(free_slots, constants)?)),
        field("start", run.start),
        field("mode", run.mode),
    ]);
    lines.extend(run.title.map(|title| field("title", title)));
    lines.extend(run.faction.map(|faction| field("faction", faction)));
    lines.extend(run.gold.map(|gold| field("gold", gold)));
    let uses: Vec<_> = run.uses.iter().map(|name| field(name, "allowed")).collect();
    if !uses.is_empty() {
        lines.push(format!("\"use\": {{{}}}", uses.join(", ")));
    }
    // None of these bots does anything about the party. Some look at its size
    let mut party = vec![field("team", "keep")];
    party.extend(run.party_size.map(|size| field("size", number(size))));
    lines.push(format!("\"party\": {{{}}}", party.join(", ")));
    // Utils.au3: VanquishMoveAggroAndKillInRange, MoveAggroAndKillInRange
    let mut fight = vec![field("range", number(calculate(DEFAULT_RANGE, constants)?))];
    if run.chases {
        fight.push(field("chase", true));
    }
    lines.push(format!("\"fight\": {{{}}}", fight.join(", ")));
    let actions = run.actions.join(",\n\t\t");
    lines.push(format!("\"actions\": [\n\t\t{actions}\n\t]"));
    Ok(format!("{{\n\t{}\n}}\n", lines.join(",\n\t")))
}

/// The free slots and the duration of a bot, as they are written there.
// BotsHub.au3: AddFarmToFarmMap(name, function, free slots, duration)
pub(crate) fn registered<'a>(farm: &str, hub: &'a str) -> Result<(&'a str, &'a str), String> {
    hub.lines()
        .filter_map(|line| autoit::call(line.trim()))
        .find_map(|(name, arguments)| match arguments[..] {
            [_, function, free_slots, duration]
                if name == "AddFarmToFarmMap" && function == farm =>
            {
                Some((free_slots, duration))
            }
            _ => None,
        })
        .ok_or_else(|| format!("{farm} is not in BotsHub.au3"))
}

/// Of the functions for fighting in Utils.au3, when they are called without a range.
const DEFAULT_RANGE: &str = "$WIDE_PLAYER_AGGRO_RANGE";
pub(crate) const MINUTE: f64 = 60_000.0;
pub(crate) const SECOND: f64 = 1000.0;

pub(crate) fn field(name: &str, value: impl Into<Value>) -> String {
    format!("\"{name}\": {}", value.into())
}

/// Without `.0` for whole numbers.
pub(crate) fn number(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// `[x, y]`
struct Point(String);

struct Npc {
    at: Point,
    dialogs: Vec<String>,
    note: &'static str,
    /// The original goes on without having reached it.
    optional: bool,
}

struct Foe {
    at: Point,
    note: String,
    range: Option<f64>,
}

/// What was found on the way through the functions.
struct Run<'a> {
    source: &'a str,
    constants: &'a Constants,
    start: String,
    mode: String,
    title: Option<String>,
    faction: Option<&'static str>,
    gold: Option<u32>,
    uses: Vec<&'static str>,
    /// In milliseconds. `None` if the original has no limit.
    max_duration: Option<f64>,
    party_size: Option<f64>,
    /// Foes that run away are followed: the vanquishes do that.
    chases: bool,
    left_out: &'static [(&'static str, &'static str, &'static str)],
    actions: Vec<String>,

    /// Inside the loop that leaves the outpost: the map it leads to.
    leaving_to: Option<String>,
    /// Inside the loop that enters a mission with the map ID of its outpost.
    is_entering: bool,
    foes: Vec<Foe>,
    /// Foes that have an action.
    done: usize,
    checked: bool,

    // Not an action yet, because the next statement may belong to it. In this order
    walk: Vec<Point>,
    npc: Option<Npc>,
    /// In milliseconds.
    pause: f64,
}

/// Calls that need no action.
const LEFT_OUT: [&str; 7] = [
    // Messages
    "Info",
    // Watching for a wiped party is part of every bot
    "ResetFailuresCounter",
    "AdlibRegister",
    "AdlibUnRegister",
    // Part of `exit`
    "WaitMapLoading",
    // Every run ends in the outpost
    "ResignAndReturnToOutpost",
    // SupportTeam.au3: opens the hero panels of the game window, which nothing here needs
    "SupportTeamOpenHeroPanels",
];

impl<'a> Run<'a> {
    fn new(source: &'a str, constants: &'a Constants) -> Self {
        Self {
            source,
            constants,
            start: String::new(),
            mode: String::new(),
            title: None,
            faction: None,
            gold: None,
            uses: Vec::new(),
            max_duration: None,
            party_size: None,
            chases: false,
            left_out: &[],
            actions: Vec::new(),
            leaving_to: None,
            is_entering: false,
            foes: Vec::new(),
            done: 0,
            checked: false,
            walk: Vec::new(),
            npc: None,
            pause: 0.0,
        }
    }

    /// What every bot has.
    fn check(&self) -> Result<(), String> {
        let problem = if self.start.is_empty() {
            "has no outpost"
        } else if self.mode.is_empty() {
            "sets no mode"
        } else if self.foes.is_empty() || self.done != self.foes.len() {
            "does not go to all foes"
        } else if self.chases && !self.checked {
            "does not check that the area is vanquished"
        } else {
            return Ok(());
        };
        Err(problem.into())
    }

    fn function(&mut self, name: &str) -> Result<(), String> {
        let statements = autoit::function(self.source, name)
            .ok_or_else(|| format!("there is no function {name}"))?;
        let mut rest = &statements[..];
        while let [statement, after @ ..] = rest {
            let is_left_out = |(function, text, _): &(&str, &str, &str)| {
                *function == name && *text == statement.text
            };
            if self.left_out.iter().any(is_left_out) {
                rest = after;
                continue;
            }
            let used = self.statement(&statement.text, after);
            let used = used.map_err(|problem| format!("line {}: {problem}", statement.line))?;
            rest = after.get(used..).unwrap_or_default();
        }
        Ok(())
    }

    /// Gives how many of the statements after it belong to it.
    fn statement(&mut self, text: &str, after: &[Statement]) -> Result<usize, String> {
        if let Some(map) = text.strip_prefix("While GetMapID() <> ") {
            self.leaving_to = Some(id(map)?);
            return Ok(0);
        }
        // The player is close to where the mission begins: only that shows that it has left the outpost
        if text.starts_with("While Not IsAgentInRange(GetMyAgent(), $startX, $startY, ") {
            self.is_entering = true;
            return Ok(0);
        }
        if text == "WEnd" {
            self.leaving_to = None;
            if std::mem::take(&mut self.is_entering) {
                // Time for the mission to load. `wait_map` waits for that, and talks again if it comes right after the talk
                self.pause = 0.0;
                self.finish_pending();
                let start = self.start.clone();
                self.act("wait_map", [field("map", start), field("mission", true)]);
            }
            return Ok(0);
        }
        if let Some((_, table)) = text
            .split_once("$foes")
            .filter(|_| text.starts_with("Local "))
        {
            self.foes = self.table(table)?;
            return Ok(0);
        }
        if let Some(last) = text.strip_prefix("For $i = ") {
            return self.foe_loop(last, after);
        }
        if text == "If Not GetAreaVanquished() Then" {
            let end = after.iter().position(|statement| statement.text == "EndIf");
            self.check_vanquished();
            return end.map(|end| end + 1).ok_or("EndIf is missing".into());
        }
        // What follows a loop that ends with the last foe
        if text == "Error('The map has not been completely vanquished.')" {
            self.check_vanquished();
            return Ok(0);
        }
        if let Some(size) = text
            .strip_prefix("If GetPartySize() <> ")
            .and_then(|text| text.strip_suffix(" Then"))
        {
            self.party_size = Some(calculate(size, self.constants)?);
            let end = after.iter().position(|statement| statement.text == "EndIf");
            return end.map(|end| end + 1).ok_or("EndIf is missing".into());
        }
        // Of the check whether the player is in the outpost, the only one with these
        if text == "Else" || text == "EndIf" || text.starts_with("Local Static $start") {
            return Ok(0);
        }
        let is_wrong_map_check = text.starts_with("If GetMapID() <> $ID_");
        let is_setup_note = text.starts_with('$') && text.ends_with("_setup = True");
        if is_wrong_map_check || is_setup_note || text.starts_with("Return") {
            return Ok(0);
        }
        // Hard mode is always on, and the setup is part of every run
        let text = match text.split_once(" Then ") {
            Some(("If IsHardmodeEnabled()", then)) => then,
            Some((condition, then)) if condition.starts_with("If Not $") => {
                match condition.split_once(" And ") {
                    Some((_, setup)) => setup.strip_suffix(" == $FAIL").unwrap_or(setup),
                    None => then,
                }
            }
            _ => text.strip_prefix("Local $result = ").unwrap_or(text),
        };
        // One foe of the table on its own
        if let Some(index) = text.strip_prefix("If MoveAggroAndKillInRange($foes[") {
            let index = index.split(']').next().and_then(|index| index.parse().ok());
            let index: usize = index.ok_or("a foe that is not known")?;
            if text.replace(&format!("$foes[{index}]"), "$foes[$i]") != ONE_WITHOUT_CHASE {
                return Err(format!("unknown statement: {text}"));
            }
            self.go_to_foes(index, index + 1, false)?;
            return Ok(0);
        }
        let unknown = || format!("unknown statement: {text}");
        let (name, arguments) = autoit::call(text).ok_or_else(unknown)?;
        self.call(name, &arguments)?.ok_or_else(unknown)?;
        Ok(0)
    }

    /// The inner `None` stands for a call that is not known.
    fn call(&mut self, name: &str, arguments: &[&str]) -> Result<Option<()>, String> {
        match (name, arguments) {
            ("TravelToOutpost", [map, "$district_name"]) => {
                let map = id(map)?;
                if !self.start.is_empty() && self.start != map {
                    return Err(format!("starts in {} and {map}", self.start));
                }
                self.start = map;
            }
            ("SwitchMode", ["$ID_HARD_MODE"]) => self.mode = "hard".into(),
            ("SwitchMode", ["$ID_NORMAL_MODE"]) => self.mode = "normal".into(),
            ("SwitchToHardModeIfEnabled", []) => self.mode = "user".into(),
            ("SetDisplayedTitle", [title]) => {
                let title = id(title)?.to_ascii_lowercase();
                self.title = Some(title.trim_end_matches("_title").into());
            }
            ("ManageFactionPointsLuxonFarm", []) => self.faction = Some("luxon"),
            ("ManageFactionPointsKurzickFarm", []) => self.faction = Some("kurzick"),
            // Utils.au3: 100 for the blessing and 50 to bribe the priest
            ("GetGoldForShrineBenediction", []) => self.gold = Some(150),
            ("UseConset", []) => self.uses.push("conset"),
            ("UseSummoningStone", []) => self.uses.push("summoning_stone"),

            ("MoveTo", [x, y]) => {
                if self.npc.is_some() || self.pause > 0.0 {
                    self.finish_pending();
                }
                self.walk.push(self.point(x, y)?);
            }
            ("Move", [x, y]) => {
                let at = self.point(x, y)?;
                let map = self.leaving_to.clone();
                let map = map.ok_or("walks without waiting outside of an outpost")?;
                self.finish_pending();
                self.act("exit", [format!("\"at\": {}", at.0), field("map", map)]);
            }
            // Time for the map to change, part of `exit`
            ("Sleep" | "RandomSleep", [_]) if self.leaving_to.is_some() => {}
            ("Sleep" | "RandomSleep", [time]) => self.pause += calculate(time, self.constants)?,

            ("MoveAggroAndKill", [x, y, note]) => {
                let fields = [
                    field("note", autoit::texts(note).concat()),
                    format!("\"at\": {}", self.point(x, y)?.0),
                ];
                self.finish_pending();
                self.act("clear", fields);
            }

            ("GoNearestNPCToCoords", [x, y]) => self.go_to_npc(x, y, false)?,
            ("GoToNPC", [npc]) => match autoit::call(npc) {
                Some(("GetNearestNPCToCoords", arguments)) if arguments.len() == 2 => {
                    self.go_to_npc(arguments[0], arguments[1], true)?;
                }
                _ => return Ok(None),
            },
            ("Dialog", [dialog]) => {
                let npc = self.npc.as_mut().ok_or("a dialog without an NPC")?;
                npc.dialogs.push((*dialog).to_owned());
                // `talk` waits for the dialog by itself
                self.pause = 0.0;
            }
            ("TakeFactionBlessing", [faction]) => {
                let npc = self.npc.take().ok_or("a blessing without an NPC")?;
                let faction = autoit::texts(faction).concat();
                let at = format!("\"at\": {}", npc.at.0);
                self.act("blessing", [at, field("faction", faction)]);
            }
            _ if LEFT_OUT.contains(&name) => {}
            // The functions of the vanquish itself
            (_, []) if autoit::function(self.source, name).is_some() => self.function(name)?,
            _ => return Ok(None),
        }
        Ok(Some(()))
    }

    fn go_to_npc(&mut self, x: &str, y: &str, optional: bool) -> Result<(), String> {
        let at = self.point(x, y)?;
        self.finish_pending();
        self.npc = Some(Npc {
            at,
            dialogs: Vec::new(),
            note: if self.is_entering {
                "Entering the mission"
            } else {
                "Blessing"
            },
            // The original stays in the loop until it is in the mission
            optional: optional && !self.is_entering,
        });
        Ok(())
    }

    fn act(&mut self, name: &str, fields: impl IntoIterator<Item = String>) {
        let mut all = vec![field("do", name)];
        all.extend(fields);
        self.actions.push(format!("{{{}}}", all.join(", ")));
    }

    fn finish_pending(&mut self) {
        let walk = std::mem::take(&mut self.walk);
        if !walk.is_empty() {
            let points: Vec<_> = walk.into_iter().map(|point| point.0).collect();
            self.act("run", [format!("\"points\": [{}]", points.join(", "))]);
        }
        if let Some(npc) = self.npc.take() {
            let mut fields = vec![field("note", npc.note), format!("\"at\": {}", npc.at.0)];
            if !npc.dialogs.is_empty() {
                let dialogs: Vec<_> = npc.dialogs.iter().map(|d| json!(d).to_string()).collect();
                fields.push(format!("\"dialogs\": [{}]", dialogs.join(", ")));
            }
            if npc.optional {
                fields.push(field("optional", true));
            }
            self.act("talk", fields);
        }
        let pause = std::mem::take(&mut self.pause);
        if pause > 0.0 {
            self.act("wait", [field("seconds", number(pause / SECOND))]);
        }
    }

    fn check_vanquished(&mut self) {
        self.finish_pending();
        self.act("check_vanquished", []);
        self.checked = true;
    }

    /// `last` is such as `0 To 8` or `0 To UBound($foes) - 1`.
    fn foe_loop(&mut self, last: &str, after: &[Statement]) -> Result<usize, String> {
        let (first, last) = last.split_once(" To ").ok_or("a loop that is not known")?;
        let first: usize = first.parse().map_err(|_| "a loop that is not known")?;
        let end = match last {
            "UBound($foes) - 1" => self.foes.len(),
            _ => {
                last.parse::<usize>()
                    .map_err(|_| "a loop that is not known")?
                    + 1
            }
        };
        let inside = after.iter().position(|statement| statement.text == "Next");
        let inside = inside.ok_or("Next is missing")?;
        let statements = after[..inside].iter().map(|statement| &*statement.text);
        let mut statements = statements.peekable();
        if let Some(text) = statements.next_if(|text| text.starts_with("If CheckStuck(")) {
            let limit = text
                .strip_prefix("If CheckStuck(")
                .and_then(|text| text.strip_suffix(") == $FAIL Then Return $FAIL"))
                .and_then(|arguments| autoit::split(arguments).last().copied())
                .ok_or("a time limit that is not known")?;
            self.max_duration = Some(calculate(limit, self.constants)?);
        }
        let has_range = match statements.next() {
            Some(WITHOUT_RANGE) => {
                self.chases = true;
                false
            }
            Some(WITH_RANGE) => {
                self.chases = true;
                true
            }
            Some(ONE_WITHOUT_CHASE) => false,
            _ => return Err("the loop does not go to the foes".into()),
        };
        match statements.next() {
            // `check_vanquished` comes after all foes. The format cannot stop at the last foe
            None | Some("If GetAreaVanquished() Then Return $SUCCESS") => {}
            Some(text) => return Err(format!("unknown statement in the loop: {text}")),
        }
        self.go_to_foes(first, end, has_range)?;
        Ok(inside + 1)
    }

    /// `first` and `end` are places in the table, which has to be gone through from the beginning.
    fn go_to_foes(&mut self, first: usize, end: usize, has_range: bool) -> Result<(), String> {
        if first != self.done || end <= first || end > self.foes.len() {
            return Err(format!(
                "goes to foes {first} to {} after {}",
                end.saturating_sub(1),
                self.done
            ));
        }
        self.finish_pending();
        let default = calculate(DEFAULT_RANGE, self.constants)?;
        let mut actions = Vec::new();
        for foe in &self.foes[first..end] {
            if foe.range.is_some() != has_range {
                return Err("the ranges of the foes are not used, or missing".into());
            }
            let mut fields = Vec::new();
            if !foe.note.trim().is_empty() {
                fields.push(field("note", &*foe.note));
            }
            fields.push(format!("\"at\": {}", foe.at.0));
            if let Some(range) = foe.range.filter(|range| *range != default) {
                fields.push(field("range", number(range)));
            }
            actions.push(fields);
        }
        for fields in actions {
            self.act("clear", fields);
        }
        self.done = end;
        Ok(())
    }

    /// The foes in `[][] = [[x, y, 'note', range], ...]`.
    fn table(&self, text: &str) -> Result<Vec<Foe>, String> {
        let list = text.split_once('=').map(|(_, list)| list.trim());
        let list = list.and_then(inside_brackets).ok_or("not a list")?;
        let row = |row: &str| {
            let cells = inside_brackets(row).map(autoit::split).unwrap_or_default();
            let (x, y, note, range) = match cells[..] {
                [x, y, note] => (x, y, note, None),
                [x, y, note, range] => (x, y, note, Some(calculate(range, self.constants)?)),
                _ => return Err(format!("not a foe: {row}")),
            };
            Ok(Foe {
                at: self.point(x, y)?,
                note: autoit::texts(note).concat(),
                range,
            })
        };
        autoit::split(list).into_iter().map(row).collect()
    }

    fn point(&self, x: &str, y: &str) -> Result<Point, String> {
        let x = number(calculate(x, self.constants)?);
        let y = number(calculate(y, self.constants)?);
        Ok(Point(format!("[{x}, {y}]")))
    }
}

const WITHOUT_RANGE: &str = "If VanquishMoveAggroAndKillInRange($foes[$i][0], $foes[$i][1], $foes[$i][2]) == $FAIL Then Return $FAIL";
const WITH_RANGE: &str = "If VanquishMoveAggroAndKillInRange($foes[$i][0], $foes[$i][1], $foes[$i][2], $foes[$i][3]) == $FAIL Then Return $FAIL";

const ONE_WITHOUT_CHASE: &str = "If MoveAggroAndKillInRange($foes[$i][0], $foes[$i][1], $foes[$i][2]) == $FAIL Then Return $FAIL";

fn inside_brackets(text: &str) -> Option<&str> {
    text.trim().strip_prefix('[')?.strip_suffix(']')
}

/// `$ID_Leviathan_Pits` is `LEVIATHAN_PITS` in the tables.
pub(crate) fn id(constant: &str) -> Result<String, String> {
    let name = constant.to_ascii_uppercase();
    let name = name.strip_prefix("$ID_").map(str::to_owned);
    name.ok_or_else(|| format!("not an ID: {constant}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The actions of a small vanquish with `statement` in it.
    fn actions(statement: &str) -> Result<Vec<String>, String> {
        let source = format!(
            "Func Farm()
	TravelToOutpost($ID_Cavalon, $district_name)
	SwitchMode($ID_HARD_MODE)
	{statement}
	Local $foes[][] = [ _
		_ ; blessing
		[1,	-2,	'A, b',	$WIDE_PLAYER_AGGRO_RANGE	], _ ; first
		[3,	4,	' ',	$RANGE_SPIRIT + 500			] _
	]
	For $i = 0 To UBound($foes) - 1
		If CheckStuck($foes[$i][2], 1.5 * $DURATION) == $FAIL Then Return $FAIL
		{WITH_RANGE}
	Next
	If Not GetAreaVanquished() Then
		Return $FAIL
	EndIf
EndFunc"
        );
        let mut constants = Constants::new();
        let ranges = "Global Const $RANGE_EARSHOT = 1000,		$RANGE_SPIRIT = 2500
Global Const $WIDE_PLAYER_AGGRO_RANGE = $RANGE_EARSHOT * 1.5
Global Const $DURATION = 20 * 60 * 1000";
        add_constants(&mut constants, ranges);
        let mut run = Run::new(&source, &constants);
        run.function("Farm")?;
        run.check()?;
        assert_eq!(run.max_duration, Some(30.0 * MINUTE));
        Ok(run.actions)
    }

    const FOES: [&str; 3] = [
        r#"{"do": "clear", "note": "A, b", "at": [1, -2]}"#,
        r#"{"do": "clear", "at": [3, 4], "range": 3000}"#,
        r#"{"do": "check_vanquished"}"#,
    ];

    #[test]
    fn foes_have_their_range_if_it_is_not_the_usual_one() {
        assert_eq!(actions("Info('Hello')").unwrap(), FOES);
    }

    #[test]
    fn a_dialog_and_a_pause_belong_to_the_npc_before_them() {
        let found = actions(
            "MoveTo(5, 6)\nMoveTo(7, 8)\nGoToNPC(GetNearestNPCToCoords(7, 9))\nSleep(1000)\nDialog(0x84)\nSleep(1500)",
        );
        let expected = [
            r#"{"do": "run", "points": [[5, 6], [7, 8]]}"#,
            r#"{"do": "talk", "note": "Blessing", "at": [7, 9], "dialogs": ["0x84"], "optional": true}"#,
            r#"{"do": "wait", "seconds": 1.5}"#,
        ];
        assert_eq!(found.unwrap(), [&expected[..], &FOES].concat());
    }

    #[test]
    fn entering_a_mission_ends_with_waiting_for_it() {
        let found = actions(
            "Local Static $startX = -391
	While Not IsAgentInRange(GetMyAgent(), $startX, $startY, $RANGE_EARSHOT)
	GoToNPC(GetNearestNPCToCoords(7, 9))
	Dialog(0x88)
	Sleep(8000)
	WEnd",
        );
        let expected = [
            r#"{"do": "talk", "note": "Entering the mission", "at": [7, 9], "dialogs": ["0x88"]}"#,
            r#"{"do": "wait_map", "map": "CAVALON", "mission": true}"#,
        ];
        assert_eq!(found.unwrap(), [&expected[..], &FOES].concat());
    }

    #[test]
    fn foes_are_only_chased_in_vanquishes_and_none_is_passed_over() {
        let route = |body: &str| {
            let source = format!(
                "Func Farm()
	TravelToOutpost($ID_Cavalon, $district_name)
	SwitchToHardModeIfEnabled()
	Local Static $foes[][] = [[1, 2, 'A'], [3, 4, 'B'], [5, 6, 'C']]
	{body}
EndFunc"
            );
            let mut constants = Constants::new();
            constants.insert("WIDE_PLAYER_AGGRO_RANGE".into(), 1500.0);
            let mut run = Run::new(&source, &constants);
            run.function("Farm")?;
            run.check()?;
            Ok::<_, String>((run.chases, run.actions.len()))
        };
        let on_its_own = |index| ONE_WITHOUT_CHASE.replace("$i", index);
        let rest = format!("For $i = 1 To 2\n{ONE_WITHOUT_CHASE}\nNext");
        let all = format!("{}\n{rest}", on_its_own("0"));
        assert_eq!(route(&all), Ok((false, 3)));
        assert!(route(&rest).is_err());
        assert!(route(&on_its_own("0")).is_err());
        // x of one foe and y of another
        let mixed = on_its_own("0").replace("$foes[0][1]", "$foes[1][1]");
        assert!(route(&format!("{mixed}\n{rest}")).is_err());
    }

    #[test]
    fn nothing_unknown_is_left_out_without_notice() {
        for statement in [
            "CommandAll(1, 2)",
            "If GetIsDead() Then Return $FAIL",
            "MoveTo(1, 2, 50)",
            "Move(1, 2)",
        ] {
            let problem = actions(statement).unwrap_err();
            assert!(problem.starts_with("line 4: "), "{statement}: {problem}");
        }
    }
}
