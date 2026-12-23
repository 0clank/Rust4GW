//! What is valid in a file but cannot be played yet. A package that builds a part takes it out here.

use crate::File;
use crate::format::{Bot, Content, Play};
use crate::mistake::Mistake;

impl File {
    /// Everything in the file that this version cannot play, to be shown before a run. Empty if it can be played.
    pub fn not_built_yet(&self) -> Vec<Mistake> {
        let found = match &self.content {
            Content::Bot(bot) => bot_parts(bot),
            Content::Step(_) => Vec::new(),
        };
        found
            .into_iter()
            .map(|(place, what)| Mistake {
                file: self.path.clone(),
                line: Some(self.lines.line(place)),
                place: place.into(),
                reason: format!("not built yet: {what}"),
            })
            .collect()
    }
}

/// Place and what is there.
type Part = (&'static str, &'static str);

// docs/bot-format.md: When each part is built
fn bot_parts(bot: &Bot) -> Vec<Part> {
    let mut found = Vec::new();
    if !bot.variants.is_empty() {
        found.push(("variants", "variants"));
    }
    if let Play::Script(_) = &bot.play {
        found.push(("script", "Python scripts"));
    }
    found
}
