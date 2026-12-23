//! What is valid in a file but cannot be played yet. A package that builds a part takes it out here.

use crate::File;
use crate::format::{Action, ActionKind, Bot, Consumables, Content, Play};
use crate::mistake::{Mistake, entry};

impl File {
    /// Everything in the file that this version cannot play, to be shown before a run. Empty if it can be played.
    ///
    /// Defaults count too: picking up items is one, so until that is built a bot has to say `"loot": false`. Otherwise it
    /// would do less than its file says.
    pub fn not_built_yet(&self) -> Vec<Mistake> {
        let found = match &self.content {
            Content::Bot(bot) => bot_parts(bot),
            Content::Step(step) => {
                let actions = step.actions.iter().enumerate();
                let parts = actions
                    .map(|(index, action)| kind_parts(&action.kind, &entry("actions", index)));
                parts.flatten().collect()
            }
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
    let parts = [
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
    let mut found = kind_parts(&action.kind, place);
    // Said once for the whole bot already if it is the default
    if action.fight.loot && !bot.fight.loot {
        found.push((format!("{place}.loot"), "picking up items".into()));
    }
    if action.fight.chests && !bot.fight.chests {
        found.push((format!("{place}.chests"), "opening chests".into()));
    }
    found
}

fn kind_parts(kind: &ActionKind, place: &str) -> Vec<Part> {
    if !is_built(kind) {
        let name = kind.name();
        return vec![(format!("{place}.do"), format!("the action {name:?}"))];
    }
    if matches!(kind, ActionKind::Route { loot: Some(_), .. }) {
        return vec![(format!("{place}.loot"), "picking up items".into())];
    }
    Vec::new()
}

/// Whether it can be played. All that is not needs items.
fn is_built(kind: &ActionKind) -> bool {
    !matches!(
        kind,
        ActionKind::Use { .. }
            | ActionKind::Loot { .. }
            | ActionKind::Drop
            | ActionKind::Skill { .. }
            | ActionKind::Bear { .. }
            | ActionKind::Blast { .. }
            | ActionKind::GolemBomb { .. }
            | ActionKind::KegBoss { .. }
    )
}
