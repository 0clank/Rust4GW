//! Reads the actions.

use std::time::Duration;

use gw_api::quests::{QuestStep, quest_of};
use gw_core::{Answer, DialogId, Gold, ModelId, Position, Profession, SkillId, range};
use gw_engine::{Defend, Guard, ItemFilter, MissionFoe, MissionGoal, MissionOpener, MoveOptions};
use serde_json::Value;

use super::reader::{Fields, Node, Reader};
use crate::format::{
    Action, ActionKind, Behaviour, Expect, Faction, Fight, Heal, HeroTarget, Heroes, Marker,
    SkillTarget,
};

/// In both kinds of file.
// CampaignStory.au3: CAMPAIGN_STORY_ACTION_NAMES. `walk_to`, `kneel` and `quest` are new
const COMMON: [&str; 22] = [
    "route",
    "run",
    "exit",
    "wait_map",
    "travel",
    "talk",
    "use",
    "loot",
    "drop",
    "wait",
    "hold",
    "flag",
    "unflag",
    "follow",
    "walk_to",
    "kneel",
    "quest",
    "skill",
    "bear",
    "blast",
    "golem_bomb",
    "keg_boss",
];
/// About a character that grows up in a campaign.
const ONLY_IN_STEPS: [&str; 3] = ["second_profession", "learn", "craft"];
const ONLY_IN_BOTS: [&str; 21] = [
    "clear",
    "defend",
    "sweep",
    "hunt",
    "enter_mission",
    "mission",
    "blessing",
    "check_vanquished",
    "weapon",
    "hero_skill",
    "use_skill",
    "leave_outpost",
    "run_past",
    "run_among",
    "pull",
    "pause",
    "open_chests",
    "behaviour",
    "abandon",
    "buy",
    "resign",
];
/// Those whose place can be where the game points to for a quest.
const WITH_MARKER: [&str; 5] = ["route", "exit", "talk", "hold", "loot"];

pub const FACTIONS: [(&str, Faction); 2] =
    [("luxon", Faction::Luxon), ("kurzick", Faction::Kurzick)];

pub const BEHAVIOURS: [(&str, Behaviour); 3] = [
    ("fight", Behaviour::Fight),
    ("guard", Behaviour::Guard),
    ("avoid", Behaviour::Avoid),
];

impl Reader<'_> {
    /// Steps have no fields for fighting.
    pub fn step_action(&mut self, node: Node) -> Option<Action> {
        // AutoSweep.au3: AutoSweepFight, which gives up earlier than the bots
        let fight = Fight {
            timeout: Duration::from_secs(3 * 60),
            ..Fight::default()
        };
        self.action(node, false, |_, _| fight)
    }

    pub fn bot_action(&mut self, node: Node, defaults: Fight) -> Option<Action> {
        self.action(node, true, |r, fields| r.fight(fields, defaults))
    }

    fn action(
        &mut self,
        node: Node,
        is_bot: bool,
        fight: impl FnOnce(&mut Self, &mut Fields) -> Fight,
    ) -> Option<Action> {
        let mut fields = self.object(node)?;
        let name = self.need(&mut fields, "do", Self::text);
        let note = self.maybe(&mut fields, "note", Self::text);
        let optional = self.maybe(&mut fields, "optional", Self::flag);
        let here = self.maybe(&mut fields, "here", Self::map);
        // Without a known name, nobody knows which of the other fields are right
        let name = name?;
        let (also, others) = match is_bot {
            true => (&ONLY_IN_BOTS[..], &ONLY_IN_STEPS[..]),
            false => (&ONLY_IN_STEPS[..], &ONLY_IN_BOTS[..]),
        };
        if !COMMON.contains(&&*name) && !also.contains(&&*name) {
            let reason = if others.contains(&&*name) {
                format!("the action {name:?} is not for this kind of file")
            } else {
                let known = [&COMMON, also].concat().join(", ");
                format!("there is no action {name:?}. Known: {known}")
            };
            self.report(&format!("{}.do", fields.place), reason);
            return None;
        }
        if name == "buy" && optional == Some(true) {
            // The run would go on and be repeated, with all of its gold to spend again
            let place = format!("{}.optional", fields.place);
            self.report(&place, "is not possible for an action that spends gold");
        }
        let marker = match WITH_MARKER.contains(&&*name) {
            true => self.maybe(&mut fields, "marker", Self::quest),
            false => None,
        };
        let marker = marker.map(|quest| Marker {
            quest,
            is_only_place: ["at", "points"]
                .iter()
                .all(|key| !fields.left.contains_key(*key)),
        });
        // First the fields of the action itself: some of them have the name of a field for fighting
        let kind = self.kind(&name, &mut fields, is_bot, marker.is_some());
        let fight = fight(self, &mut fields);
        self.finish(fields);
        Some(Action {
            note,
            optional: optional.unwrap_or(false),
            here,
            fight,
            marker,
            kind: kind?,
        })
    }

    /// The fields for fighting, with `defaults` for those that are not there.
    pub fn fight(&mut self, fields: &mut Fields, defaults: Fight) -> Fight {
        let range = self.maybe(fields, "range", Self::fight_range);
        let timeout = self.maybe(fields, "timeout", Self::seconds);
        let mut flag = |name, default| self.maybe(fields, name, Self::flag).unwrap_or(default);
        Fight {
            range: range.unwrap_or(defaults.range),
            timeout: timeout.unwrap_or(defaults.timeout),
            chase: flag("chase", defaults.chase),
            call_target: flag("call_target", defaults.call_target),
            flag_heroes: flag("flag_heroes", defaults.flag_heroes),
            approach_first: flag("approach_first", defaults.approach_first),
            lead_out: flag("lead_out", defaults.lead_out),
            loot: flag("loot", defaults.loot),
            chests: flag("chests", defaults.chests),
        }
    }

    fn fight_range(&mut self, node: Node) -> Option<f32> {
        let Value::String(name) = &node.value else {
            return self.distance(node);
        };
        let found = range::by_name(name);
        if found.is_none() {
            self.report(&node.place, format!("there is no range {name:?}"));
        }
        found
    }

    /// Reads all fields before looking at any, so that all mistakes are found.
    // CampaignStory.au3: CampaignStoryActionProblem has the fields that are needed, and the function of each action the defaults
    fn kind(
        &mut self,
        name: &str,
        fields: &mut Fields,
        is_bot: bool,
        has_marker: bool,
    ) -> Option<ActionKind> {
        let timeout = |r: &mut Self, fields: &mut Fields, default| {
            r.maybe(fields, "seconds", Self::seconds)
                .unwrap_or(Duration::from_secs(default))
        };
        // Fields that the steps do not have, so there they are unknown
        let only_in_bots = |r: &mut Self, fields: &mut Fields, name| {
            is_bot && r.maybe(fields, name, Self::flag).unwrap_or(false)
        };
        Some(match name {
            // CampaignStoryRoute
            "route" => {
                let points = match has_marker {
                    true => self
                        .maybe(fields, "points", Self::points)
                        .or(Some(Vec::new())),
                    false => self.need(fields, "points", Self::points),
                };
                let clear = self.maybe(fields, "clear", Self::distance);
                // The model of an item, or like in any action whether to pick up items
                let is_model = fields
                    .left
                    .get("loot")
                    .is_some_and(|loot| !loot.is_boolean());
                let loot = if is_model {
                    self.maybe(fields, "loot", Self::model)
                } else {
                    None
                };
                ActionKind::Route {
                    points: points?,
                    clear,
                    loot,
                }
            }
            // CampaignStoryRun
            "run" => {
                let points = self.need(fields, "points", Self::points);
                let flag = self.maybe(fields, "flag", Self::flag);
                ActionKind::Run {
                    points: points?,
                    flag: flag.unwrap_or(false),
                }
            }
            // CampaignStoryExit
            "exit" => {
                let at = match has_marker {
                    true => self
                        .maybe(fields, "at", Self::point)
                        .or(Some(Position::default())),
                    false => self.need(fields, "at", Self::point),
                };
                let map = self.need(fields, "map", Self::map);
                let part = only_in_bots(self, fields, "part");
                ActionKind::Exit {
                    at: at?,
                    map: map?,
                    part,
                }
            }
            // CampaignStoryWaitMap
            "wait_map" => {
                let map = self.need(fields, "map", Self::map);
                let timeout = timeout(self, fields, 120);
                let mission = only_in_bots(self, fields, "mission");
                ActionKind::WaitMap {
                    map: map?,
                    timeout,
                    mission,
                }
            }
            // CampaignStoryTravel
            "travel" => ActionKind::Travel {
                map: self.need(fields, "map", Self::map)?,
            },
            "walk_to" => ActionKind::WalkTo {
                map: self.need(fields, "map", Self::map)?,
            },
            // CampaignStoryTalk
            "talk" => {
                let who = ["at", "model", "name"];
                if !has_marker && !who.iter().any(|key| fields.left.contains_key(*key)) {
                    self.report(&fields.place, "needs `at`, `model`, `name` or `marker`");
                }
                let dialogs = self.maybe(fields, "dialogs", |r, node| r.list(node, Self::answer));
                let skip_if_done = only_in_bots(self, fields, "skip_if_done");
                if skip_if_done && !dialogs.iter().flatten().any(is_in_log) {
                    let place = format!("{}.skip_if_done", fields.place);
                    self.report(
                        &place,
                        "needs a dialog that takes a quest or its reward, such as {\"take\": \"DESTRUCTIVE_RESEARCH\"}",
                    );
                }
                ActionKind::Talk {
                    at: self.maybe(fields, "at", Self::point),
                    model: self.maybe(fields, "model", Self::model),
                    name: self.maybe(fields, "name", Self::text),
                    dialogs: dialogs.unwrap_or_default(),
                    skip_if_done,
                    expect: self.maybe(fields, "expect", |r, node| {
                        let choices =
                            [("bundle", Expect::Bundle), ("cinematic", Expect::Cinematic)];
                        r.one_of(node, &choices)
                    }),
                }
            }
            // CampaignStoryUse
            "use" => {
                let at = self.need(fields, "at", Self::point);
                let run = self.maybe(fields, "run", Self::flag);
                let times = self.maybe(fields, "times", |r, node| r.whole(node, 1, 10));
                ActionKind::Use {
                    at: at?,
                    run: run.unwrap_or(false),
                    times: times.unwrap_or(1),
                }
            }
            // CampaignStoryAction
            "loot"
                if is_bot
                    && !has_marker
                    && !fields.left.contains_key("model")
                    && !fields.left.contains_key("at") =>
            {
                if fields.left.contains_key("seconds") {
                    let place = format!("{}.seconds", fields.place);
                    let reason =
                        "is only for a `model` or a place. To wait first, use the action \"wait\"";
                    self.report(&place, reason);
                    fields.left.remove("seconds");
                }
                let rounds = self.maybe(fields, "rounds", |r, node| r.whole(node, 1, 20));
                ActionKind::LootAll {
                    rounds: rounds.unwrap_or(1),
                }
            }
            "loot" => {
                let at = if is_bot {
                    self.maybe(fields, "at", Self::point)
                } else {
                    None
                };
                let model = match at.is_some() || has_marker {
                    true => self.maybe(fields, "model", Self::model),
                    false => Some(self.need(fields, "model", Self::model)?),
                };
                let timeout = timeout(self, fields, 10);
                ActionKind::Loot {
                    item: ItemFilter { model, at },
                    timeout,
                }
            }
            "drop" => ActionKind::Drop,
            "wait" => ActionKind::Wait {
                time: self.need(fields, "seconds", Self::seconds)?,
            },
            // CampaignStoryAction
            "hold" => {
                let at = match has_marker {
                    true => self
                        .maybe(fields, "at", Self::point)
                        .or(Some(Position::default())),
                    false => self.need(fields, "at", Self::point),
                };
                let radius = self.maybe(fields, "radius", Self::distance);
                let timeout = timeout(self, fields, 600);
                // 0 is the default in the original
                let quiet = self.maybe(fields, "quiet", |r, node| match node.value.as_f64() {
                    Some(0.0) => None,
                    _ => r.seconds(node),
                });
                let until = self.maybe(fields, "until", |r, node| {
                    let mut fields = r.object(node)?;
                    let model = r.need(&mut fields, "model", Self::model);
                    let at = r.need(&mut fields, "at", Self::point);
                    r.finish(fields);
                    model.zip(at)
                });
                ActionKind::Hold {
                    at: at?,
                    radius: radius.unwrap_or(range::SPIRIT),
                    timeout,
                    quiet,
                    until,
                }
            }
            "defend" => {
                let who = self.need(fields, "who", Self::models);
                let at = self.need(fields, "at", Self::point);
                let radius = self.maybe(fields, "radius", Self::distance);
                let guards = self.maybe(fields, "guards", |r, node| {
                    r.some(node, |r, node| {
                        let mut fields = r.object(node)?;
                        let at = r.need(&mut fields, "at", Self::point);
                        let heroes = r.need(&mut fields, "heroes", |r, node| {
                            r.some(node, Self::hero_index)
                        });
                        r.finish(fields);
                        Some(Guard {
                            at: at?,
                            heroes: heroes?,
                        })
                    })
                });
                let hunt = self.maybe(fields, "hunt", Self::models);
                let until = self.maybe(fields, "until", Self::models);
                let limit = timeout(self, fields, 3_600);
                ActionKind::Defend(Defend {
                    who: who?,
                    at: at?,
                    radius: radius.unwrap_or(range::SPIRIT),
                    guards: guards.unwrap_or_default(),
                    hunt: hunt.unwrap_or_default(),
                    until: until.unwrap_or_default(),
                    limit,
                })
            }
            // CampaignStoryFlag
            "flag" => {
                let at = self.need(fields, "at", Self::point);
                let heroes = self.maybe(fields, "heroes", Self::heroes);
                ActionKind::Flag {
                    at: at?,
                    heroes: heroes.unwrap_or(Heroes::All),
                }
            }
            "unflag" => ActionKind::Unflag {
                heroes: self
                    .maybe(fields, "heroes", Self::heroes)
                    .unwrap_or(Heroes::All),
            },
            "kneel" => ActionKind::Kneel,
            "quest" => {
                let quest = self.need(fields, "quest", Self::quest);
                let radius = self.maybe(fields, "radius", Self::distance);
                let until = self.maybe(fields, "until", Self::map);
                let timeout = timeout(self, fields, 900);
                ActionKind::Quest {
                    quest: quest?,
                    until,
                    radius: radius.unwrap_or(range::SPIRIT),
                    timeout,
                }
            }
            "second_profession" => {
                let at = self.need(fields, "at", Self::point);
                let quest = self.need(fields, "quest", Self::quest);
                let answers = self.need(fields, "answers", Self::answers_by_profession);
                ActionKind::SecondProfession {
                    at: at?,
                    quest: quest?,
                    answers: answers?,
                }
            }
            "learn" => ActionKind::Learn {
                at: self.need(fields, "at", Self::point)?,
            },
            "craft" => ActionKind::Craft,
            // CampaignStoryFollow, and CampaignStoryFindNPC for `at`
            "follow" => {
                let model = self.need(fields, "model", Self::model);
                let at = self.maybe(fields, "at", Self::point);
                let until = self.need(fields, "until", Self::point);
                let radius = self.maybe(fields, "radius", Self::distance);
                let range = self.maybe(fields, "range", Self::distance);
                let timeout = timeout(self, fields, 600);
                ActionKind::Follow {
                    model: model?,
                    at,
                    until: until?,
                    radius: radius.unwrap_or(800.0),
                    range: range.unwrap_or(range::NEARBY),
                    timeout,
                }
            }
            // CampaignStoryWaitSkill
            "skill" => ActionKind::Skill {
                skills: self.need(fields, "skills", |r, node| {
                    r.some(node, |r, node| r.whole(node, 1, u32::MAX).map(SkillId))
                })?,
            },
            // CampaignStoryBear
            "bear" => {
                let at = self.need(fields, "at", Self::point);
                let timeout = timeout(self, fields, 300);
                ActionKind::Bear { at: at?, timeout }
            }
            // CampaignStoryBlast
            "blast" => {
                let keeper = self.need(fields, "keeper", Self::model);
                let at = self.need(fields, "at", Self::point);
                let past = self.need(fields, "past", Self::point);
                ActionKind::Blast {
                    keeper: keeper?,
                    at: at?,
                    past: past?,
                }
            }
            // CampaignStoryGolemBomb
            "golem_bomb" => {
                let golem = self.need(fields, "golem", Self::model);
                let item = self.need(fields, "item", Self::model);
                let charger = self.need(fields, "charger", Self::point);
                let at = self.maybe(fields, "at", Self::point);
                let timeout = timeout(self, fields, 900);
                ActionKind::GolemBomb {
                    golem: golem?,
                    item: item?,
                    charger: charger?,
                    at,
                    timeout,
                }
            }
            // CampaignStoryKegBoss
            "keg_boss" => {
                let boss = self.need(fields, "boss", Self::model);
                let keeper = self.need(fields, "keeper", Self::model);
                let kegs = self.maybe(fields, "kegs", |r, node| r.whole(node, 1, u32::MAX));
                let at = self.maybe(fields, "at", Self::point);
                let timeout = timeout(self, fields, 1500);
                ActionKind::KegBoss {
                    boss: boss?,
                    keeper: keeper?,
                    kegs: kegs.unwrap_or(3),
                    at,
                    timeout,
                }
            }

            // Its range is the one for fighting
            "clear" => ActionKind::Clear {
                at: self.need(fields, "at", Self::point)?,
            },
            "sweep" => ActionKind::Sweep {
                hunt: self.maybe(fields, "hunt", Self::flag).unwrap_or(true),
                whole_map: self.maybe(fields, "whole_map", Self::flag).unwrap_or(false),
            },
            "hunt" => {
                let quest = self.need(fields, "quest", Self::quest);
                let boss = self.maybe(fields, "boss", Self::text);
                let at = self.maybe(fields, "at", |r, node| r.some(node, Self::point));
                ActionKind::Hunt {
                    quest: quest?,
                    boss,
                    at: at.unwrap_or_default(),
                }
            }
            "enter_mission" => {
                let map = self.need(fields, "map", Self::map);
                let timeout = timeout(self, fields, 120);
                ActionKind::EnterMission { map: map?, timeout }
            }
            "mission" => {
                let goals = self.need(fields, "goals", |r, node| r.some(node, Self::mission_goal));
                let map = self.maybe(fields, "map", Self::map);
                let timeout = timeout(self, fields, 3_600);
                let goals = goals?;
                if map.is_none() && goals.last().is_some_and(|goal| !goal.can_be_reached()) {
                    let place = format!("{}.goals", fields.place);
                    let reason = "the last goal needs `dead`, `below` or `reach`, or the action a `map`: otherwise nothing ends it";
                    self.report(&place, reason);
                }
                ActionKind::Mission {
                    goals,
                    map,
                    timeout,
                }
            }
            "blessing" => {
                let at = self.need(fields, "at", Self::point);
                let faction = self.need(fields, "faction", |r, node| r.one_of(node, &FACTIONS));
                ActionKind::Blessing {
                    at: at?,
                    faction: faction?,
                }
            }
            "check_vanquished" => ActionKind::CheckVanquished,
            "weapon" => ActionKind::Weapon {
                set: self.need(fields, "set", |r, node| r.small(node, 1, 4))?,
            },
            "hero_skill" => {
                let hero = self.need(fields, "hero", Self::hero_index);
                let slot = self.need(fields, "slot", Self::slot);
                let target = self.maybe(fields, "target", |r, node| {
                    r.one_of(node, &[("player", HeroTarget::Player)])
                });
                let after = self.maybe(fields, "after", Self::seconds_or_none);
                ActionKind::HeroSkill {
                    hero: hero?,
                    slot: slot?,
                    target: target.unwrap_or(HeroTarget::Hero),
                    after,
                }
            }
            "use_skill" => {
                let slot = self.need(fields, "slot", Self::slot);
                let foe = self.maybe(fields, "foe_near", Self::point);
                let wait = self.maybe(fields, "wait", Self::seconds);
                let force = self.maybe(fields, "force", Self::flag);
                ActionKind::UseSkill {
                    slot: slot?,
                    target: foe.map_or(SkillTarget::Player, SkillTarget::FoeNear),
                    wait,
                    force: force.unwrap_or(false),
                }
            }
            "leave_outpost" => {
                let way = self.need(fields, "way", Self::points);
                let map = self.need(fields, "map", Self::map);
                let back = self.maybe(fields, "back", Self::points);
                ActionKind::LeaveOutpost {
                    way: way?,
                    map: map?,
                    back: back.unwrap_or_default(),
                }
            }
            "run_past" => {
                let points = self.need(fields, "points", Self::points);
                let precision = self.maybe(fields, "precision", Self::distance);
                let heal = self.maybe(fields, "heal", |r, node| {
                    let mut fields = r.object(node)?;
                    let slot = r.need(&mut fields, "slot", Self::slot);
                    let percent = r.need(&mut fields, "below", |r, node| r.small(node, 1, 99));
                    r.finish(fields);
                    Some(Heal {
                        slot: slot?,
                        below: f32::from(percent?) / 100.0,
                    })
                });
                ActionKind::RunPast {
                    points: points?,
                    precision: precision.unwrap_or(MoveOptions::default().precision),
                    heal,
                }
            }
            // The range is where the foes are, not where to fight
            "run_among" | "pull" => {
                let at = self.need(fields, "at", Self::point);
                let range = self.need(fields, "range", Self::fight_range);
                let (at, range) = (at?, range?);
                match name {
                    "pull" => ActionKind::Pull { at, range },
                    _ => ActionKind::RunAmong { at, range },
                }
            }
            "pause" => {
                let time = self.need(fields, "seconds", Self::seconds);
                let while_foes = self.maybe(fields, "while_foes_within", Self::fight_range);
                let until_foes = self.maybe(fields, "until_foes_within", Self::fight_range);
                ActionKind::Pause {
                    time: time?,
                    while_foes,
                    until_foes,
                }
            }
            "open_chests" => ActionKind::OpenChests {
                range: self
                    .maybe(fields, "range", Self::fight_range)
                    .unwrap_or(range::EARSHOT),
            },
            "behaviour" => {
                let heroes = self.need(fields, "heroes", |r, node| r.some(node, Self::hero_index));
                let behaviour =
                    self.need(fields, "behaviour", |r, node| r.one_of(node, &BEHAVIOURS));
                ActionKind::Behaviour {
                    heroes: heroes?,
                    behaviour: behaviour?,
                }
            }
            "abandon" => ActionKind::Abandon {
                quest: self.need(fields, "quest", Self::quest)?,
            },
            "buy" => {
                let material = self.need(fields, "material", Self::basic_material);
                let amount = self.need(fields, "amount", |r, node| {
                    let place = node.place.clone();
                    let amount = r.whole(node, 1, u32::MAX)?;
                    if !amount.is_multiple_of(10) {
                        r.report(
                            &place,
                            "must be a multiple of 10: traders sell ten at a time",
                        );
                        return None;
                    }
                    Some(amount)
                });
                let gold = self.need(fields, "gold", |r, node| {
                    r.whole(node, 1, Gold::MOST_STORED)
                });
                ActionKind::Buy {
                    material: material?,
                    amount: amount?,
                    gold: gold?,
                }
            }
            "resign" => ActionKind::Resign,
            // A name from the lists at the top that is missing here
            _ => {
                let place = format!("{}.do", fields.place);
                self.report(&place, format!("the action {name:?} cannot be read"));
                return None;
            }
        })
    }

    fn mission_goal(&mut self, node: Node) -> Option<MissionGoal> {
        let mut goal = self.object(node)?;
        let fields = &mut goal;
        let name = self.need(fields, "name", Self::text);
        let way = self.maybe(fields, "way", Self::points);
        let dead = self.maybe(fields, "dead", |r, node| {
            r.some(node, |r, node| {
                let (model, at) = r.model_at(node)?;
                Some(MissionFoe { model, at })
            })
        });
        let below = self.maybe(fields, "below", |r, node| {
            let mut fields = r.object(node)?;
            let model = r.need(&mut fields, "model", Self::model);
            let percent = r.need(&mut fields, "percent", |r, node| r.small(node, 1, 99));
            r.finish(fields);
            Some((model?, f32::from(percent?) / 100.0))
        });
        let reach = self.maybe(fields, "reach", Self::point);
        let passes_others = self.maybe(fields, "pass_others", Self::flag);
        let first = self.maybe(fields, "first", Self::models);
        let guarded = self.maybe(fields, "guard", |r, node| {
            let mut fields = r.object(node)?;
            let model = r.need(&mut fields, "model", Self::model);
            let leads = r.maybe(&mut fields, "leads", Self::flag);
            r.finish(fields);
            Some((model?, leads.unwrap_or(false)))
        });
        let opener = self.maybe(fields, "opener", |r, node| {
            let (model, at) = r.model_at(node)?;
            Some(MissionOpener { model, at })
        });
        let carries = self.maybe(fields, "carry", |r, node| {
            let mut fields = r.object(node)?;
            let model = r.need(&mut fields, "model", Self::model);
            let strikes = r.maybe(&mut fields, "put_down_beside", |r, node| {
                let mut fields = r.object(node)?;
                let model = r.need(&mut fields, "model", Self::model);
                r.finish(fields);
                model
            });
            let waits = r.maybe(&mut fields, "waits", Self::seconds_or_none);
            r.finish(fields);
            Some((model?, strikes, waits))
        });
        self.finish(goal);
        Some(MissionGoal {
            name: name?,
            way: way.unwrap_or_default(),
            dead: dead.unwrap_or_default(),
            below,
            reach,
            passes_others: passes_others.unwrap_or(false),
            first: first.unwrap_or_default(),
            guarded: guarded.map(|(model, _)| model),
            is_led: guarded.is_some_and(|(_, leads)| leads),
            opener,
            carries: carries.map(|(model, ..)| model),
            waits: carries.and_then(|(.., waits)| waits),
            strikes: carries.and_then(|(_, strikes, _)| strikes),
        })
    }

    /// Somebody of this kind, and perhaps around which place.
    fn model_at(&mut self, node: Node) -> Option<(ModelId, Option<Position>)> {
        let mut fields = self.object(node)?;
        let model = self.need(&mut fields, "model", Self::model);
        let at = self.maybe(&mut fields, "at", Self::point);
        self.finish(fields);
        Some((model?, at))
    }

    /// `[{"model": 3129}]`
    fn models(&mut self, node: Node) -> Option<Vec<ModelId>> {
        self.some(node, |r, node| {
            let mut fields = r.object(node)?;
            let model = r.need(&mut fields, "model", Self::model);
            r.finish(fields);
            model
        })
    }

    fn heroes(&mut self, node: Node) -> Option<Heroes> {
        self.some(node, Self::hero_index).map(Heroes::Some)
    }

    /// The text of an answer, what it does with a quest, such as `{"take": "MISSING_DAUGHTER"}`, or its number: `"0x84"`, or the
    /// same without quotes.
    fn answer(&mut self, node: Node) -> Option<Answer> {
        match &node.value {
            Value::String(text) => {
                let answer = Answer::read(text);
                if answer.is_none() {
                    let reason =
                        format!("must be the text of an answer, or \"0x84\", not {text:?}");
                    self.report(&node.place, reason);
                }
                answer
            }
            Value::Object(_) => self.answer_about_quest(node),
            _ => self
                .whole(node, 1, u32::MAX)
                .map(|id| Answer::Id(DialogId(id))),
        }
    }

    /// `{"assassin": "0x813D08"}`
    fn answers_by_profession(&mut self, node: Node) -> Option<Vec<(Profession, DialogId)>> {
        let mut fields = self.object(node)?;
        let mut answers = Vec::new();
        for profession in Profession::ALL {
            let id = self.maybe(&mut fields, profession.name(), |r, node| {
                let id = node.value.as_str().and_then(Answer::read);
                match id {
                    Some(Answer::Id(id)) => Some(id),
                    _ => r.must_be(&node, "the ID of an answer such as \"0x84\""),
                }
            });
            answers.extend(id.map(|id| (profession, id)));
        }
        self.finish(fields);
        Some(answers)
    }

    fn answer_about_quest(&mut self, node: Node) -> Option<Answer> {
        let mut fields = self.object(node)?;
        if fields.left.len() != 1 {
            self.report(&fields.place, "needs exactly one field, such as `take`");
            return None;
        }
        let mut answer = None;
        for step in QuestStep::ALL {
            if let Some(quest) = self.maybe(&mut fields, step.name(), Self::quest) {
                answer = Some(step.answer(quest).into());
            }
        }
        self.finish(fields);
        answer
    }
}

/// Whether the quest log shows if the dialog did something.
fn is_in_log(answer: &Answer) -> bool {
    let Answer::Id(dialog) = answer else {
        return false;
    };
    matches!(
        quest_of(*dialog),
        Some((_, QuestStep::Take | QuestStep::TakeReward))
    )
}
