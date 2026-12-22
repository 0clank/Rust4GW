//! What is valid in a file but cannot be played yet. A package that builds a part takes it out here.

use crate::File;
use crate::format::{Action, ActionKind, Bot, Consumables, Content, Play, Team};
use crate::mistake::{Mistake, entry};

impl File {
    /// Everything in the file that this version cannot play, to be shown before a run. Empty if it can be played.
    ///
    /// Defaults count too: picking up items is one, so until that is built a bot has to say `"loot": false`. Otherwise it
    /// would do less than its file says.
    pub fn not_built_yet(&self) -> Vec<Mistake> {
        let found = match &self.content {
            Content::Bot(bot) => bot_parts(bot),
            Content::Step(_) => vec![("format".into(), "campaign steps".into())],
        };
        found
            .into_iter()
            .map(|(place, what)| Mistake {
                file: self.path.clone(),
                line: Some(self.lines.line(&place)),
                place,
                reason: format!("not built yet: {what}"),
            })
            .collect()
    }
}

/// Place and what is there.
type Part = (String, String);

// docs/bot-format.md: When each part is built
fn bot_parts(bot: &Bot) -> Vec<Part> {
    let team = match bot.party.team {
        Team::Keep => None,
        _ => Some("changing the party. Only the team \"keep\" is"),
    };
    let parts = [
        ("title", bot.title.is_some(), "showing a title"),
        (
            "faction",
            bot.faction.is_some(),
            "handing in faction points",
        ),
        ("gold", bot.gold.is_some(), "carrying gold"),
        (
            "use",
            bot.consumables != Consumables::default(),
            "using consumables",
        ),
        ("player", !bot.player.is_empty(), "checking the character"),
        ("party.team", team.is_some(), team.unwrap_or_default()),
        (
            "party.size",
            bot.party.size.is_some(),
            "checking the size of the party",
        ),
        ("fight.loot", bot.fight.loot, LOOT),
        ("fight.chests", bot.fight.chests, CHESTS),
        ("variants", !bot.variants.is_empty(), "variants"),
    ];
    let mut found: Vec<Part> = parts
        .into_iter()
        .filter(|(_, is_used, _)| *is_used)
        .map(|(place, _, what)| (place.into(), what.into()))
        .collect();
    match &bot.play {
        Play::Actions(actions) => {
            for (index, action) in actions.iter().enumerate() {
                found.extend(action_parts(bot, action, &entry("actions", index)));
            }
        }
        Play::Script(_) => found.push(("script".into(), "Python scripts".into())),
    }
    found
}

const LOOT: &str = "picking up items. It is the default, so set it to false";
const CHESTS: &str = "opening chests. It is the default, so set it to false";

fn action_parts(bot: &Bot, action: &Action, place: &str) -> Vec<Part> {
    let mut found = Vec::new();
    if let Some(name) = unbuilt(&action.kind) {
        found.push((format!("{place}.do"), format!("the action {name:?}")));
    }
    // Said once for the whole bot already if it is the default
    if action.fight.loot && !bot.fight.loot {
        found.push((format!("{place}.loot"), "picking up items".into()));
    }
    if action.fight.chests && !bot.fight.chests {
        found.push((format!("{place}.chests"), "opening chests".into()));
    }
    found
}

/// The name of an action that cannot be played yet.
fn unbuilt(kind: &ActionKind) -> Option<&'static str> {
    Some(match kind {
        ActionKind::Run { .. }
        | ActionKind::Exit { .. }
        | ActionKind::Blessing { .. }
        | ActionKind::Clear { .. }
        | ActionKind::CheckVanquished => return None,
        ActionKind::Route { .. } => "route",
        ActionKind::WaitMap { .. } => "wait_map",
        ActionKind::Travel { .. } => "travel",
        ActionKind::Talk { .. } => "talk",
        ActionKind::Use { .. } => "use",
        ActionKind::Loot { .. } => "loot",
        ActionKind::Drop => "drop",
        ActionKind::Wait { .. } => "wait",
        ActionKind::Hold { .. } => "hold",
        ActionKind::Flag { .. } => "flag",
        ActionKind::Unflag { .. } => "unflag",
        ActionKind::Follow { .. } => "follow",
        ActionKind::Skill { .. } => "skill",
        ActionKind::Bear { .. } => "bear",
        ActionKind::Blast { .. } => "blast",
        ActionKind::GolemBomb { .. } => "golem_bomb",
        ActionKind::KegBoss { .. } => "keg_boss",
        ActionKind::Weapon { .. } => "weapon",
        ActionKind::HeroSkill { .. } => "hero_skill",
        ActionKind::Behaviour { .. } => "behaviour",
        ActionKind::Resign => "resign",
    })
}
