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

    /// The bot in the file, or the variant of it with this name.
    pub fn bot(&self, variant: Option<&str>) -> Result<&Bot, Vec<Mistake>> {
        let mistake = |place: &str, reason: String| Mistake {
            file: self.path.clone(),
            line: Some(self.lines.line(place)),
            place: place.into(),
            reason,
        };
        let bot = match &self.content {
            Content::Bot(bot) => bot,
            Content::Step(_) => return Err(vec![mistake("format", "is not a bot".into())]),
        };
        let Some(name) = variant else {
            return Ok(bot);
        };
        let found = bot.variants.iter().find(|variant| variant.name == name);
        found.map(|variant| &variant.bot).ok_or_else(|| {
            let reason = format!("there is no variant \"{name}\" any more, choose another one");
            vec![mistake("variants", reason)]
        })
    }
}

/// Place and what is there.
type Part = (&'static str, &'static str);

// docs/bot-format.md: When each part is built
fn bot_parts(bot: &Bot) -> Vec<Part> {
    match &bot.play {
        Play::Script(_) => vec![("script", "Python scripts")],
        Play::Planned => vec![("planned", "nothing plays this mission")],
        Play::CampaignStep { .. } => {
            vec![("campaign_step", "only the campaign plays this mission")]
        }
        Play::Actions(_) if bot.consumables.morale.is_some() => vec![(
            "use.morale",
            "only scripts use items against the death penalty",
        )],
        Play::Actions(_) => Vec::new(),
    }
}
