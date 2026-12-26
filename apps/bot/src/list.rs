//! Which bots the list on the left shows. No GPUI in here, like in `hub`.

use std::collections::HashMap;

use crate::bots::BotFile;

/// What the user searches for, and the categories opened or closed by hand.
#[derive(Debug, Default)]
pub struct BotList {
    search: String,
    is_open: HashMap<String, bool>,
}

/// A category, with the bots in it that fit the search.
#[derive(Debug, PartialEq)]
pub struct Group<'a> {
    pub category: &'a str,
    /// Closed ones still say how many bots they have.
    pub is_open: bool,
    pub bots: Vec<&'a BotFile>,
}

impl BotList {
    pub fn search_for(&mut self, text: &str) {
        self.search = text.to_lowercase();
    }

    pub fn is_searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    /// Every word has to be somewhere in the name, the category, the description, or the name of the campaign that a mission is
    /// from.
    fn fits(&self, bot: &BotFile) -> bool {
        let description = bot.description.as_deref().unwrap_or_default();
        let campaign = bot
            .story
            .map(|story| story.campaign.name())
            .unwrap_or_default();
        let text = format!("{}\n{}\n{description}\n{campaign}", bot.name, bot.category);
        let text = text.to_lowercase();
        self.search
            .split_whitespace()
            .all(|word| text.contains(word))
    }

    /// The categories in the order of the bots. At first only the one with the selected bot is open. While searching, all
    /// are, and those without a hit are left out.
    pub fn groups<'a>(&self, bots: &'a [BotFile], selected: Option<&BotFile>) -> Vec<Group<'a>> {
        let mut groups: Vec<Group> = Vec::new();
        for bot in bots.iter().filter(|bot| self.fits(bot)) {
            match groups.last_mut() {
                Some(group) if group.category == bot.category => group.bots.push(bot),
                _ => groups.push(Group {
                    category: &bot.category,
                    is_open: self.is_searching() || self.is_open(&bot.category, selected),
                    bots: vec![bot],
                }),
            }
        }
        groups
    }

    fn is_open(&self, category: &str, selected: Option<&BotFile>) -> bool {
        let by_hand = self.is_open.get(category).copied();
        by_hand.unwrap_or_else(|| selected.is_some_and(|bot| bot.category == category))
    }

    /// Not while searching: then all are open.
    pub fn open_or_close(&mut self, category: &str, selected: Option<&BotFile>) {
        if !self.is_searching() {
            let is_open = self.is_open(category, selected);
            self.is_open.insert(category.to_owned(), !is_open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::BotState;

    fn bot(category: &str, name: &str, description: &str) -> BotFile {
        BotFile {
            path: name.into(),
            name: name.into(),
            category: category.into(),
            story: None,
            description: Some(description.into()),
            duration: None,
            start: None,
            has_own_team: false,
            record: false,
            variants: Vec::new(),
            builds: Vec::new(),
            plans: Vec::new(),
            campaign: None,
            campaign_step: None,
            state: BotState::Ready,
            problems: Vec::new(),
        }
    }

    fn bots() -> [BotFile; 3] {
        [
            bot("Farms", "Raptors", "Kills raptors for the Asura title"),
            bot("Farms", "Feathers", "Kills sensali"),
            bot("Vanquish", "Magus Stones", "For the Asura title"),
        ]
    }

    /// `+Farms: Raptors` for an open category, `-Farms: Raptors` for a closed one.
    fn shown(list: &BotList, selected: Option<&BotFile>) -> Vec<String> {
        let bots = bots();
        let groups = list.groups(&bots, selected).into_iter().map(|group| {
            let sign = if group.is_open { '+' } else { '-' };
            let names: Vec<_> = group.bots.iter().map(|bot| bot.name.as_str()).collect();
            format!("{sign}{}: {}", group.category, names.join(", "))
        });
        groups.collect()
    }

    #[test]
    fn a_search_shows_hits_in_closed_categories_and_leaves_out_the_rest() {
        let mut list = BotList::default();
        list.search_for("ASURA title");
        let hits = ["+Farms: Raptors", "+Vanquish: Magus Stones"];
        assert_eq!(shown(&list, None), hits);
        list.search_for("asura vanq");
        assert_eq!(shown(&list, None), ["+Vanquish: Magus Stones"]);
        list.search_for("nothing like it");
        assert!(shown(&list, None).is_empty());
        list.search_for("  ");
        let all = ["-Farms: Raptors, Feathers", "-Vanquish: Magus Stones"];
        assert_eq!(shown(&list, None), all);
    }

    #[test]
    fn the_category_of_the_selected_bot_is_open_until_it_is_closed_by_hand() {
        let bots = bots();
        let selected = Some(&bots[2]);
        let mut list = BotList::default();
        let one_open = ["-Farms: Raptors, Feathers", "+Vanquish: Magus Stones"];
        assert_eq!(shown(&list, selected), one_open);
        list.open_or_close("Vanquish", selected);
        list.open_or_close("Farms", selected);
        let changed = ["+Farms: Raptors, Feathers", "-Vanquish: Magus Stones"];
        assert_eq!(shown(&list, selected), changed);
    }
}
