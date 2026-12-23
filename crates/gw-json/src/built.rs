//! What is valid in a file but cannot be played yet. A package that builds a part takes it out here.

use crate::File;
use crate::format::{ActionKind, Bot, Content, Play};
use crate::mistake::{Mistake, entry};

impl File {
    /// Everything in the file that this version cannot play, to be shown before a run. Empty if it can be played.
    pub fn not_built_yet(&self) -> Vec<Mistake> {
        let found = match &self.content {
            Content::Bot(bot) => bot_parts(bot),
            Content::Step(step) => {
                let actions = step.actions.iter().enumerate();
                let parts = actions
                    .map(|(index, action)| kind_part(&action.kind, &entry("actions", index)));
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
    let mut found = Vec::new();
    if !bot.variants.is_empty() {
        found.push(("variants".into(), "variants".into()));
    }
    match &bot.play {
        Play::Actions(actions) => {
            for (index, action) in actions.iter().enumerate() {
                found.extend(kind_part(&action.kind, &entry("actions", index)));
            }
        }
        Play::Script(_) => found.push(("script".into(), "Python scripts".into())),
    }
    found
}

fn kind_part(kind: &ActionKind, place: &str) -> Option<Part> {
    let is_missing = matches!(
        kind,
        ActionKind::Skill { .. }
            | ActionKind::Bear { .. }
            | ActionKind::Blast { .. }
            | ActionKind::GolemBomb { .. }
            | ActionKind::KegBoss { .. }
    );
    is_missing.then(|| {
        let name = kind.name();
        (format!("{place}.do"), format!("the action {name:?}"))
    })
}
