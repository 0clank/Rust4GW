//! Which bots the list on the left shows. No GPUI in here, like in `hub`.

use std::collections::HashMap;

use gw_json::format::{Farmed, StoryCampaign};

use crate::bots::BotFile;

/// What the user searches for, and the groups opened or closed by hand.
#[derive(Debug, Default)]
pub struct BotList {
    search: String,
    is_open: HashMap<GroupKey, bool>,
}

/// A category, or one part of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GroupKey {
    category: String,
    part: Option<Part>,
}

/// What the bots of a large category are divided by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Campaign(StoryCampaign),
    Farmed(Farmed),
}

impl Part {
    fn of(bot: &BotFile) -> Option<Self> {
        let campaign = bot.story.map(|story| Self::Campaign(story.campaign));
        // The title farms have a category of their own, which needs no part with the same name
        let farmed = bot.gives.first().filter(|it| it.name() != bot.category);
        campaign.or_else(|| farmed.copied().map(Self::Farmed))
    }

    fn name(self) -> &'static str {
        match self {
            Self::Campaign(campaign) => campaign.name(),
            Self::Farmed(farmed) => farmed.name(),
        }
    }
}

impl GroupKey {
    /// The one that a bot lies in directly.
    fn of(bot: &BotFile) -> Self {
        Self {
            category: bot.category.clone(),
            part: Part::of(bot),
        }
    }

    fn category(&self) -> Self {
        Self {
            category: self.category.clone(),
            part: None,
        }
    }

    pub fn name(&self) -> &str {
        match self.part {
            Some(part) => part.name(),
            None => &self.category,
        }
    }
}

/// With the bots in it that fit the search.
#[derive(Debug)]
pub struct Group<'a> {
    pub key: GroupKey,
    /// Closed ones still say how many bots they have.
    pub is_open: bool,
    /// The missions of the story by campaign, and the farms by what they give. Shown above the bots.
    pub parts: Vec<Group<'a>>,
    pub bots: Vec<&'a BotFile>,
}

impl<'a> Group<'a> {
    /// Also those in the parts, in the order in which they are shown.
    pub fn all_bots(&self) -> impl Iterator<Item = &'a BotFile> {
        let in_parts = self.parts.iter().flat_map(|group| &group.bots);
        in_parts.chain(&self.bots).copied()
    }
}

impl BotList {
    pub fn search_for(&mut self, text: &str) {
        self.search = text.to_lowercase();
    }

    pub fn is_searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    /// Every word has to be somewhere in the name, the category, the description, the name of the campaign that a mission is from,
    /// or what one farms with the bot.
    fn fits(&self, bot: &BotFile) -> bool {
        let description = bot.description.as_deref().unwrap_or_default();
        let campaign = bot
            .story
            .map(|story| story.campaign.name())
            .unwrap_or_default();
        let mut text = format!("{}\n{}\n{description}\n{campaign}", bot.name, bot.category);
        for farmed in &bot.gives {
            text.push('\n');
            text.push_str(farmed.name());
        }
        let text = text.to_lowercase();
        self.search
            .split_whitespace()
            .all(|word| text.contains(word))
    }

    /// The categories in the order of the bots. At first only the groups with the selected bot are open. While searching, all
    /// are, and those without a hit are left out.
    pub fn groups<'a>(&self, bots: &'a [BotFile], selected: Option<&BotFile>) -> Vec<Group<'a>> {
        let mut groups: Vec<Group> = Vec::new();
        for bot in bots.iter().filter(|bot| self.fits(bot)) {
            let key = GroupKey::of(bot);
            let mut group = self.group(&mut groups, key.category(), selected);
            if key.part.is_some() {
                group = self.group(&mut group.parts, key, selected);
            }
            group.bots.push(bot);
        }
        groups
    }

    /// The last of these groups, or a new one if that is another.
    fn group<'a, 'b>(
        &self,
        groups: &'b mut Vec<Group<'a>>,
        key: GroupKey,
        selected: Option<&BotFile>,
    ) -> &'b mut Group<'a> {
        if groups.last().is_none_or(|last| last.key != key) {
            groups.push(Group {
                is_open: self.is_searching() || self.is_open(&key, selected),
                key,
                parts: Vec::new(),
                bots: Vec::new(),
            });
        }
        let last = groups.len() - 1;
        &mut groups[last]
    }

    fn is_open(&self, key: &GroupKey, selected: Option<&BotFile>) -> bool {
        let by_hand = self.is_open.get(key).copied();
        by_hand.unwrap_or_else(|| {
            let selected = selected.map(GroupKey::of);
            selected.is_some_and(|one| one == *key || one.category() == *key)
        })
    }

    /// Not while searching: then all are open.
    pub fn open_or_close(&mut self, key: &GroupKey, selected: Option<&BotFile>) {
        if !self.is_searching() {
            let is_open = self.is_open(key, selected);
            self.is_open.insert(key.clone(), !is_open);
        }
    }
}

#[cfg(test)]
mod tests {
    use gw_json::format::Story;

    use super::*;
    use crate::bots::BotState;

    fn bot(category: &str, name: &str, description: &str) -> BotFile {
        BotFile {
            route: None,
            path: name.into(),
            name: name.into(),
            category: category.into(),
            gives: Vec::new(),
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
            first_part: None,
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

    fn missions() -> [BotFile; 4] {
        let mission = |name, campaign, place| BotFile {
            story: Some(Story { campaign, place }),
            ..bot("Missions", name, "")
        };
        [
            bot("Missions", "Underworld", ""),
            mission("Zen Daijun", StoryCampaign::Factions, 2),
            mission("Vizunah Square", StoryCampaign::Factions, 3),
            mission("Chahbek Village", StoryCampaign::Nightfall, 1),
        ]
    }

    /// `+Farms: Raptors` for an open group, `-Farms: Raptors` for a closed one. Parts come after their category.
    fn shown_of(bots: &[BotFile], list: &BotList, selected: Option<&BotFile>) -> Vec<String> {
        let line = |group: &Group| {
            let sign = if group.is_open { '+' } else { '-' };
            let names: Vec<_> = group.bots.iter().map(|bot| bot.name.as_str()).collect();
            format!("{sign}{}: {}", group.key.name(), names.join(", "))
        };
        let groups = list.groups(bots, selected);
        let lines = groups
            .iter()
            .flat_map(|group| std::iter::once(group).chain(&group.parts));
        lines.map(line).collect()
    }

    fn shown(list: &BotList, selected: Option<&BotFile>) -> Vec<String> {
        shown_of(&bots(), list, selected)
    }

    fn key(category: &str, campaign: Option<StoryCampaign>) -> GroupKey {
        GroupKey {
            category: category.into(),
            part: campaign.map(Part::Campaign),
        }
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
        list.open_or_close(&key("Vanquish", None), selected);
        list.open_or_close(&key("Farms", None), selected);
        let changed = ["+Farms: Raptors, Feathers", "-Vanquish: Magus Stones"];
        assert_eq!(shown(&list, selected), changed);
    }
    #[test]
    fn each_campaign_opens_and_closes_by_itself() {
        let bots = missions();
        let selected = Some(&bots[1]);
        let mut list = BotList::default();
        let factions = "+Factions: Zen Daijun, Vizunah Square";
        let one_open = [
            "+Missions: Underworld",
            factions,
            "-Nightfall: Chahbek Village",
        ];
        assert_eq!(shown_of(&bots, &list, selected), one_open);
        list.open_or_close(&key("Missions", Some(StoryCampaign::Nightfall)), selected);
        let two_open = [
            "+Missions: Underworld",
            factions,
            "+Nightfall: Chahbek Village",
        ];
        assert_eq!(shown_of(&bots, &list, selected), two_open);
        list.open_or_close(&key("Missions", Some(StoryCampaign::Factions)), selected);
        let other_open = [
            "+Missions: Underworld",
            "-Factions: Zen Daijun, Vizunah Square",
            "+Nightfall: Chahbek Village",
        ];
        assert_eq!(shown_of(&bots, &list, selected), other_open);
    }

    #[test]
    fn farms_are_listed_by_what_they_give_and_found_by_all_of_it() {
        let farm = |category, name, gives: &[Farmed]| BotFile {
            gives: gives.to_vec(),
            ..bot(category, name, "")
        };
        let bots = [
            // One of the user that does not say it
            bot("Farms", "My own", ""),
            farm("Farms", "Kappa", &[Farmed::Weapons, Farmed::Nicholas]),
            farm("Farms", "Skale Fins", &[Farmed::Nicholas]),
            farm("Titles", "Ferndale", &[Farmed::Titles]),
        ];
        let mut list = BotList::default();
        let only_its_own = [
            "+Farms: My own",
            "-Weapons: Kappa",
            "+Gifts for Nicholas: Skale Fins",
            // No part with the same name again
            "-Titles: Ferndale",
        ];
        assert_eq!(shown_of(&bots, &list, Some(&bots[2])), only_its_own);
        list.search_for("nicholas");
        let hits = [
            "+Farms: ",
            "+Weapons: Kappa",
            "+Gifts for Nicholas: Skale Fins",
        ];
        assert_eq!(shown_of(&bots, &list, None), hits);
    }

    #[test]
    fn a_search_opens_only_the_campaigns_with_a_hit_and_the_first_hit_is_the_top_one() {
        let bots = missions();
        let mut list = BotList::default();
        list.search_for("nightfall");
        let hits = ["+Missions: ", "+Nightfall: Chahbek Village"];
        assert_eq!(shown_of(&bots, &list, None), hits);
        list.search_for("missions");
        let groups = list.groups(&bots, None);
        let all = groups.iter().flat_map(Group::all_bots);
        let names: Vec<_> = all.map(|bot| bot.name.as_str()).collect();
        let in_order = [
            "Zen Daijun",
            "Vizunah Square",
            "Chahbek Village",
            "Underworld",
        ];
        assert_eq!(names, in_order);
    }
}
