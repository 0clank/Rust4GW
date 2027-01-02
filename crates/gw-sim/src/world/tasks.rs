//! Plays what there is to do for a [`Task`].

use std::sync::Arc;

use gw_core::{AgentId, DialogId, Faction, MapId, QuestId};

use super::{Happened, World};
use crate::Stuff;
use crate::mission::Mission;
use crate::quest::{Marks, Part, Person, Reward, Task, Word};
use crate::unit::Role;

/// A character cannot carry more.
// https://wiki.guildwars.com/wiki/Gold
const MOST_GOLD: u32 = 100_000;

#[derive(Default)]
pub(super) struct Tasks {
    all: Vec<Arc<Task>>,
    /// Those in the log, with the number of the part that is the next to do. After the last one, the reward waits.
    begun: Vec<(QuestId, usize)>,
    done: Vec<QuestId>,
}

impl Tasks {
    pub fn new(all: Vec<Task>) -> Self {
        Self {
            all: all.into_iter().map(Arc::new).collect(),
            ..Self::default()
        }
    }
}

/// For the scenario and for tests.
impl World {
    /// Whether the character has had the reward of a quest.
    pub fn is_quest_done(&self, quest: QuestId) -> bool {
        self.tasks.done.contains(&quest)
    }

    /// Whether the quest is in the log, or was until the character had its reward.
    pub fn has_had_quest(&self, quest: QuestId) -> bool {
        self.is_quest_done(quest) || self.tasks.begun.iter().any(|(other, _)| *other == quest)
    }

    /// The character has taken a quest, as at the beginning of the game. Nothing happens if it cannot.
    pub fn begin_quest(&mut self, quest: QuestId) {
        let Some(task) = self.task(quest).cloned() else {
            return;
        };
        if !self.can_take(&task) {
            return;
        }
        self.take_quest(quest);
        let taught = task.teaches.iter().copied();
        taught.for_each(|skill| self.learn(skill));
        self.happened(Happened::QuestTaken(quest));
        self.tasks.begun.push((quest, 0));
        self.part_begins(quest);
    }

    /// As if the character had done all of it, and only had to ask for the reward. Nothing happens if it has not taken the quest.
    pub fn end_parts(&mut self, quest: QuestId) {
        let count = self.task(quest).map_or(0, |task| task.parts.len());
        self.goes_to_part(quest, |_| count);
    }

    /// As if the character had done all of it and had its reward.
    pub fn do_quest(&mut self, quest: QuestId) {
        let task = self.tasks.all.iter().find(|task| task.id == quest).cloned();
        if let Some(task) = task.filter(|_| !self.is_quest_done(quest)) {
            self.reward_for(&task);
        }
    }
}

impl World {
    fn task(&self, quest: QuestId) -> Option<&Arc<Task>> {
        self.tasks.all.iter().find(|task| task.id == quest)
    }

    /// The quests in the log that are played here, with what is the next to do. `None`: the reward.
    fn begun(&self) -> impl Iterator<Item = (&Arc<Task>, Option<&(Part, Marks)>)> {
        let begun = self.tasks.begun.iter();
        begun.filter_map(|(quest, number)| {
            let task = self.task(*quest)?;
            Some((task, task.parts.get(*number)))
        })
    }

    fn is_person(&self, npc: usize, person: &Person) -> bool {
        let name = match &self.units[npc].role {
            Role::Npc { name, .. } => name.as_deref(),
            _ => self.units[npc].names[0].as_deref(),
        };
        person.map == self.map.id && name == Some(&person.name)
    }

    fn has_quest(&self, npc: usize, task: &Task) -> bool {
        let from = task.from.as_ref();
        from.is_some_and(|from| self.is_person(npc, from))
    }

    fn has_reward(&self, npc: usize, task: &Task) -> bool {
        let to = task.to.as_ref();
        to.is_some_and(|(to, _)| self.is_person(npc, to))
    }

    /// What somebody says about quests, and what the player can say to it.
    fn words_of(&self, npc: usize) -> Vec<(DialogId, String)> {
        let mut words = Vec::new();
        for (task, part) in self.begun() {
            let word = match part {
                Some((Part::Talk(person), _)) if self.is_person(npc, person) => Word::GoOn,
                Some((Part::Hand { to, what }, _)) if self.brings_it_to(npc, to, what) => {
                    Word::GoOn
                }
                None if self.has_reward(npc, task) => Word::AskForReward,
                _ => continue,
            };
            words.push((word.about(task.id), task.name.clone()));
        }
        for task in &self.tasks.all {
            if self.can_take(task) && self.has_quest(npc, task) {
                words.push((Word::Ask.about(task.id), task.name.clone()));
            }
        }
        words
    }

    fn can_take(&self, task: &Task) -> bool {
        let is_begun = self.tasks.begun.iter().any(|(quest, _)| *quest == task.id);
        let needs = task.needs.iter();
        !is_begun
            && !self.is_quest_done(task.id)
            && needs.copied().all(|quest| self.is_quest_done(quest))
    }

    /// Adds quests to the window that somebody has opened.
    pub(super) fn offer_quests(&mut self, npc: usize) {
        for (id, text) in self.words_of(npc) {
            self.offers(id, &text);
        }
    }

    /// The player says something to somebody. True if it was about a quest that this one knows something of.
    pub(super) fn answers_quest(&mut self, npc: AgentId, said: DialogId) -> bool {
        let Some(index) = self.find(npc) else {
            return false;
        };
        let quest = QuestId(said.0 >> 8 & 0x7FFF);
        let Some(task) = self.task(quest).cloned() else {
            return false;
        };
        let is = |word: Word| word.about(quest) == said;
        let begun = self.begun().find(|(task, _)| task.id == quest);
        let begun = begun.map(|(_, part)| part.map(|(part, _)| part.clone()));
        match begun {
            None if self.can_take(&task) && self.has_quest(index, &task) => {
                if is(Word::Ask) {
                    self.say(&task.name, &[(Word::Take.about(quest), "Accept")]);
                    return true;
                }
                if is(Word::Take) {
                    self.close_dialog();
                    self.begin_quest(quest);
                    return true;
                }
            }
            Some(Some(Part::Talk(person))) if self.is_person(index, &person) => {
                if is(Word::GoOn) {
                    self.close_dialog();
                    self.part_is_done(quest);
                    return true;
                }
            }
            Some(Some(Part::Hand { to, what })) if self.brings_it_to(index, &to, &what) => {
                if is(Word::GoOn) {
                    self.close_dialog();
                    self.empty_hands();
                    self.part_is_done(quest);
                    return true;
                }
            }
            Some(None) if self.has_reward(index, &task) => {
                if is(Word::AskForReward) {
                    self.say(&task.name, &[(Word::Reward.about(quest), "Accept")]);
                    return true;
                }
                if is(Word::Reward) {
                    self.close_dialog();
                    self.reward_for(&task);
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    fn reward_for(&mut self, task: &Task) {
        for (part, _) in &task.parts {
            if let Part::Bring { what, count, .. } = part {
                self.take_pieces(*what, *count);
            }
        }
        self.tasks.begun.retain(|(quest, _)| *quest != task.id);
        self.tasks.done.push(task.id);
        self.end_quest(task.id);
        self.quest_markers.retain(|(quest, ..)| *quest != task.id);
        // Another quest of the log is the active one then
        if let (None, Some((next, _))) = (self.active_quest, self.tasks.begun.last().copied()) {
            self.make_active(next);
        }
        let Reward {
            experience,
            gold,
            skill_points,
            attribute_points,
            points,
            skills,
        } = task.gives.clone();
        self.gain_experience(experience);
        let carried = &mut self.gold.carried;
        *carried = (*carried + gold).min(MOST_GOLD);
        if let Some(book) = &mut self.skill_book {
            book.points += skill_points;
            book.earned += skill_points;
        }
        self.character.points += attribute_points;
        if let Some((side, more)) = points {
            self.gain_points(side, more);
        }
        skills.into_iter().for_each(|skill| self.learn(skill));
        self.happened(Happened::QuestDone(task.id));
    }

    /// Shows where the quest goes on, and begins what happens there if the party is on that map.
    fn part_begins(&mut self, quest: QuestId) {
        let part = self.begun().find(|(task, _)| task.id == quest);
        let Some((task, part)) = part else {
            return;
        };
        let last = || Some(&task.to.as_ref()?.1);
        let marks = part.map_or_else(last, |(_, marks)| Some(marks));
        let marks = marks.cloned().unwrap_or_default();
        let is_last = part.is_none();
        let (comes, task) = (part.map(|(part, _)| part.clone()), task.clone());
        let begins = matches!(part, Some((Part::Play { map, .. }, _)) if *map == self.map.id);
        self.quest_markers.retain(|(other, ..)| *other != quest);
        let marks = marks.into_iter().map(|(map, at)| (quest, map, at));
        self.quest_markers.extend(marks);
        self.show_marker();
        if is_last {
            self.finish_quest(quest);
        }
        match comes {
            Some(Part::Hero(hero, is)) => {
                self.gain_hero(hero, (*is).clone());
                self.part_is_done(quest);
            }
            Some(Part::Begins(next)) => {
                self.begin_quest(next);
                self.part_is_done(quest);
            }
            Some(Part::Ends) => self.reward_for(&task),
            _ => {}
        }
        if begins && self.map.loaded && !self.is_playing() {
            self.begin_goals();
        }
    }

    /// The player stands before the one who wants a thing, and has it.
    fn brings_it_to(&self, npc: usize, to: &Person, what: &str) -> bool {
        let player = self.units.first();
        let has = player.and_then(|it| it.bundle.as_ref()?.name.as_deref());
        has == Some(what) && self.is_person(npc, to)
    }

    /// Nobody has this thing any more, and it lies nowhere on this map.
    fn is_lost(&self, what: &str) -> bool {
        let is_it = |stuff: &Stuff| stuff.name.as_deref() == Some(what);
        !self.units.iter().any(|unit| {
            unit.bundle.as_ref().is_some_and(is_it)
                || matches!(&unit.role, Role::Item { stuff } if is_it(stuff))
        })
    }

    /// The party leaves the map, and with that those who go along with it for a quest.
    pub(super) fn part_ways(&mut self) {
        let begun = self.tasks.begun.iter();
        let left = begun.filter_map(|(quest, number)| {
            let together = self.task(*quest)?.together.as_ref()?;
            let (first, is_first) = (*together.start(), together.start() == number);
            (together.contains(number) && !is_first).then_some((*quest, first))
        });
        for (quest, first) in left.collect::<Vec<_>>() {
            self.goes_to_part(quest, |_| first);
        }
    }

    /// What was the next to do for this quest is done.
    pub(super) fn part_is_done(&mut self, quest: QuestId) {
        self.goes_to_part(quest, |number| number + 1);
    }

    fn goes_to_part(&mut self, quest: QuestId, next: impl Fn(usize) -> usize) {
        let begun = self.tasks.begun.iter_mut();
        if let Some((_, number)) = begun.into_iter().find(|(other, _)| *other == quest) {
            *number = next(*number);
            let number = *number;
            self.happened(Happened::QuestGoesOn(quest, number));
            self.part_begins(quest);
        }
    }

    /// What happens on this map because of a quest in the log.
    pub(super) fn played_for_quest(&self, here: MapId) -> Option<(QuestId, Arc<Mission>)> {
        self.begun().find_map(|(task, part)| match part {
            Some((Part::Play { map, mission }, _)) if *map == here => {
                Some((task.id, mission.clone()))
            }
            _ => None,
        })
    }

    /// What a foe leaves when it dies, because a quest asks for it.
    pub(super) fn left_for_quests(&self, foe: usize) -> Vec<Stuff> {
        let foe = &self.units[foe];
        let kind = foe.fighter.as_ref().and_then(|it| it.name.as_deref());
        let names = || foe.names.iter().flatten().map(|name| &**name).chain(kind);
        let wanted = self.begun().filter_map(|(_, part)| match &part?.0 {
            Part::Bring { what, from, .. } => {
                let from = from.as_deref()?;
                let is_from = names().any(|name| name.contains(from));
                is_from.then(|| Stuff::new(*what))
            }
            _ => None,
        });
        wanted.collect()
    }

    /// Notices what the party has done by itself.
    pub(super) fn tend_tasks(&mut self) {
        if !self.map.loaded || self.tasks.begun.is_empty() {
            return;
        }
        let lost = self.begun().filter_map(|(task, part)| match &part?.0 {
            Part::Hand { what, .. } if self.is_lost(what) => Some(task.id),
            _ => None,
        });
        for quest in lost.collect::<Vec<_>>() {
            self.goes_to_part(quest, |number| number.saturating_sub(1));
        }
        let others = self.party_size().saturating_sub(1);
        let done = self.begun().filter_map(|(task, part)| {
            let is_done = match &part?.0 {
                Part::Reach(map) => *map == self.map.id,
                Part::Points(Faction::Kurzick, count) => self.factions.kurzick >= *count,
                Part::Points(Faction::Luxon, count) => self.factions.luxon >= *count,
                Part::Bring { what, count, .. } => self.carried(*what) >= *count,
                Part::Company(count) => others >= *count,
                Part::Talk(_)
                | Part::Hand { .. }
                | Part::Play { .. }
                | Part::Hero(..)
                | Part::Begins(_)
                | Part::Ends => false,
            };
            is_done.then_some(task.id)
        });
        for quest in done.collect::<Vec<_>>() {
            self.part_is_done(quest);
        }
    }

    /// The player does not want it any more.
    pub(super) fn forget_task(&mut self, quest: QuestId) {
        self.tasks.begun.retain(|(other, _)| *other != quest);
        self.quest_markers.retain(|(other, ..)| *other != quest);
    }
}
