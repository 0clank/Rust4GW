//! Turns the fixed vanquishes of BotsHub into bots.
//!
//! Everything but name and description comes from the source: the functions of a vanquish are gone through statement by
//! statement. A statement that is not known here is an error, so that nothing of the original is lost without notice.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use crate::autoit::{self, Statement};

struct Vanquish {
    /// In `src/vanquishes`.
    source: &'static str,
    /// The function that BotsHub starts.
    function: &'static str,
    file: &'static str,
    name: &'static str,
    description: &'static str,
    /// Leaves out what phase 2 cannot play, see `File::not_built_yet` in `gw-json`.
    only_phase_2: bool,
}

const VANQUISHES: [Vanquish; 7] = [
    Vanquish {
        source: "LuxonMountQinkai.au3",
        function: "LuxonMountQinkaiFarm",
        file: "mount_qinkai.json",
        name: "Mount Qinkai",
        description: "Vanquishes Mount Qinkai for Luxon points. Before you start, put together a full hero team that clears \
            hard mode easily, and carry 150 gold for the blessing. Your own build should work when its skills are simply used \
            from 1 to 8, without combos. The bot does not change your party or any build. It does not yet pick up items, open \
            chests, use consumables or hand in faction points.",
        only_phase_2: true,
    },
    Vanquish {
        source: "LuxonSilentSurf.au3",
        function: "LuxonSilentSurfFarm",
        file: "silent_surf.json",
        name: "Silent Surf",
        description: "Vanquishes Silent Surf for Luxon points. Needs a full hero team that clears hard mode easily. Your own \
            build should work when its skills are simply used from 1 to 8, without combos.",
        only_phase_2: false,
    },
    Vanquish {
        source: "KurzickDrazach.au3",
        function: "KurzickDrazachFarm",
        file: "drazach_thicket.json",
        name: "Drazach Thicket",
        description: "Vanquishes Drazach Thicket for Kurzick points, as a shorter alternative to Ferndale. Needs a full hero \
            team that clears hard mode easily. Your own build should work when its skills are simply used from 1 to 8, without \
            combos. Now and then a few foes are missed, and the run counts as failed.",
        only_phase_2: false,
    },
    Vanquish {
        source: "KurzickFerndale.au3",
        function: "KurzickFerndaleFarm",
        file: "ferndale.json",
        name: "Ferndale",
        description: "Vanquishes Ferndale for Kurzick points. Needs a full hero team that clears hard mode easily. Your own \
            build should work when its skills are simply used from 1 to 8, without combos. Always walks the whole route, even if \
            the last foe dies earlier. Now and then a few foes are missed, and the run counts as failed.",
        only_phase_2: false,
    },
    Vanquish {
        source: "Asuran.au3",
        function: "AsuranTitleFarm",
        file: "magus_stones.json",
        name: "Magus Stones",
        description: "Vanquishes Magus Stones for the Asura title, taking the blessings on the way. Needs a strong hero team.",
        only_phase_2: false,
    },
    Vanquish {
        source: "Norn.au3",
        function: "NornTitleFarm",
        file: "varajar_fells.json",
        name: "Varajar Fells",
        description: "Vanquishes Varajar Fells for the Norn title, taking the blessings on the way. Needs a strong hero team.",
        only_phase_2: false,
    },
    Vanquish {
        source: "Vanguard.au3",
        function: "VanguardTitleFarm",
        file: "dalada_uplands.json",
        name: "Dalada Uplands",
        description: "Vanquishes Dalada Uplands for the Ebon Vanguard title, taking the blessings on the way. Needs a strong \
            hero team.",
        only_phase_2: false,
    },
];

/// The bots by their file name. `read` gives a file of BotsHub.
pub fn convert(
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut constants = HashMap::new();
    add_constants(&mut constants, &read("lib/Utils.au3")?);
    let hub = read("BotsHub.au3")?;
    let mut files = BTreeMap::new();
    for vanquish in &VANQUISHES {
        let source = read(&format!("src/vanquishes/{}", vanquish.source))?;
        let mut constants = constants.clone();
        add_constants(&mut constants, &source);
        let text = bot(vanquish, &source, &hub, &constants)
            .map_err(|problem| format!("{}: {problem}", vanquish.source))?;
        files.insert(vanquish.file.to_owned(), text);
    }
    Ok(files)
}

type Constants = HashMap<String, f64>;

/// Those whose value can be worked out. A line may declare several.
fn add_constants(constants: &mut Constants, source: &str) {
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
fn calculate(text: &str, constants: &Constants) -> Result<f64, String> {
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
    vanquish: &Vanquish,
    source: &str,
    hub: &str,
    constants: &Constants,
) -> Result<String, String> {
    // BotsHub.au3: AddFarmToFarmMap(name, function, free slots, duration)
    let registered = hub
        .lines()
        .filter_map(|line| autoit::call(line.trim()))
        .find_map(|(name, arguments)| match arguments[..] {
            [_, function, free_slots, duration]
                if name == "AddFarmToFarmMap" && function == vanquish.function =>
            {
                Some((free_slots, duration))
            }
            _ => None,
        });
    let (free_slots, duration) =
        registered.ok_or_else(|| format!("{} is not in BotsHub.au3", vanquish.function))?;
    let mut run = Run::new(source, constants);
    run.function(vanquish.function)?;
    run.finish_pending();
    run.check()?;

    let mut lines = vec![
        field("format", "BotsHub bot"),
        field("version", 1),
        field("name", vanquish.name),
        field("category", "Vanquish"),
        field("description", vanquish.description),
        field("duration", number(calculate(duration, constants)? / MINUTE)),
        field("max_duration", number(run.max_duration / MINUTE)),
        field("free_slots", number(calculate(free_slots, constants)?)),
        field("start", run.start),
        field("mode", run.mode),
    ];
    if !vanquish.only_phase_2 {
        lines.extend(run.title.map(|title| field("title", title)));
        lines.extend(run.faction.map(|faction| field("faction", faction)));
        lines.extend(run.gold.map(|gold| field("gold", gold)));
        let uses: Vec<_> = run.uses.iter().map(|name| field(name, "allowed")).collect();
        if !uses.is_empty() {
            lines.push(format!("\"use\": {{{}}}", uses.join(", ")));
        }
    }
    let team = if vanquish.only_phase_2 {
        "keep"
    } else {
        "user"
    };
    lines.push(format!("\"party\": {{{}}}", field("team", team)));
    // Utils.au3: VanquishMoveAggroAndKillInRange
    let mut fight = vec![
        field("range", number(calculate(DEFAULT_RANGE, constants)?)),
        field("chase", true),
    ];
    if vanquish.only_phase_2 {
        fight.extend([field("loot", false), field("chests", false)]);
    }
    lines.push(format!("\"fight\": {{{}}}", fight.join(", ")));
    let actions = run.actions.join(",\n\t\t");
    lines.push(format!("\"actions\": [\n\t\t{actions}\n\t]"));
    Ok(format!("{{\n\t{}\n}}\n", lines.join(",\n\t")))
}

/// Of VanquishMoveAggroAndKillInRange in Utils.au3, when it is called without a range.
const DEFAULT_RANGE: &str = "$WIDE_PLAYER_AGGRO_RANGE";
const MINUTE: f64 = 60_000.0;
const SECOND: f64 = 1000.0;

fn field(name: &str, value: impl Into<Value>) -> String {
    format!("\"{name}\": {}", value.into())
}

/// Without `.0` for whole numbers.
fn number(value: f64) -> Value {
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
    /// In milliseconds.
    max_duration: f64,
    actions: Vec<String>,

    /// Inside the loop that leaves the outpost: the map it leads to.
    leaving_to: Option<String>,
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
const LEFT_OUT: [&str; 6] = [
    // Messages
    "Info",
    // Watching for a wiped party is part of every bot
    "ResetFailuresCounter",
    "AdlibRegister",
    "AdlibUnRegister",
    // Part of `exit`
    "WaitMapLoading",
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
            max_duration: 0.0,
            actions: Vec::new(),
            leaving_to: None,
            foes: Vec::new(),
            done: 0,
            checked: false,
            walk: Vec::new(),
            npc: None,
            pause: 0.0,
        }
    }

    /// What every vanquish has.
    fn check(&self) -> Result<(), String> {
        let problem = if self.start.is_empty() {
            "has no outpost"
        } else if self.mode.is_empty() {
            "sets no mode"
        } else if self.foes.is_empty() || self.done != self.foes.len() {
            "does not go to all foes"
        } else if !self.checked {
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
        if text == "WEnd" {
            self.leaving_to = None;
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
        let is_wrong_map_check = text.starts_with("If GetMapID() <> $ID_");
        let is_setup_note = text.starts_with('$') && text.ends_with("_setup = True");
        if is_wrong_map_check || is_setup_note || text.starts_with("Return") {
            return Ok(0);
        }
        // Hard mode is always on, and the setup is part of every run
        let text = match text.split_once(" Then ") {
            Some(("If IsHardmodeEnabled()", then)) => then,
            Some((condition, then)) if condition.starts_with("If Not $") => then,
            _ => text.strip_prefix("Local $result = ").unwrap_or(text),
        };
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
            optional,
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
            let mut fields = vec![field("note", "Blessing"), format!("\"at\": {}", npc.at.0)];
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
        if first != self.done || end <= first || end > self.foes.len() {
            return Err(format!(
                "goes to foes {first} to {last} after {}",
                self.done
            ));
        }
        let inside = after.iter().position(|statement| statement.text == "Next");
        let inside = inside.ok_or("Next is missing")?;
        let mut statements = after[..inside].iter().map(|statement| &*statement.text);
        self.max_duration = statements
            .next()
            .and_then(|text| text.strip_prefix("If CheckStuck("))
            .and_then(|text| text.strip_suffix(") == $FAIL Then Return $FAIL"))
            .and_then(|arguments| autoit::split(arguments).last().copied())
            .ok_or("the loop has no time limit")
            .map(|limit| calculate(limit, self.constants))??;
        let has_range = match statements.next() {
            Some(WITHOUT_RANGE) => false,
            Some(WITH_RANGE) => true,
            _ => return Err("the loop does not go to the foes".into()),
        };
        match statements.next() {
            // `check_vanquished` comes after all foes. The format cannot stop at the last foe
            None | Some("If GetAreaVanquished() Then Return $SUCCESS") => {}
            Some(text) => return Err(format!("unknown statement in the loop: {text}")),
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
        Ok(inside + 1)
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

fn inside_brackets(text: &str) -> Option<&str> {
    text.trim().strip_prefix('[')?.strip_suffix(']')
}

/// `$ID_Leviathan_Pits` is `LEVIATHAN_PITS` in the tables.
fn id(constant: &str) -> Result<String, String> {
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
        assert_eq!(run.max_duration, 30.0 * MINUTE);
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
