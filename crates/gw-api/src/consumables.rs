//! Consumables: consets, summoning stones, food and what raises the morale.

use std::collections::HashSet;
use std::time::Duration;

use gw_core::{
    ActiveEffect, Bag, BagIndex, Command, Error, HeroIndex, Instance, Item, MapId, Member, ModelId,
    Result, Session, SkillId,
};
use gw_data::item_kinds::{CONSETS, OWN_MORALE, SUMMONING_STONES, TEAM_MORALE};
use gw_data::{ITEMS, SKILLS};

use crate::inventory::{bags, carried_bags, find_carried, last_of, send_until};
use crate::wait::read_patiently;

/// Items and the effects they give to the player.
// GWA2_ID_Skills.au3: the comments and names of the effects. Utils-Storage.au3: MaintainOptionalBoosts, UseConset,
// UseCitySpeedBoost. FoW.au3: the candy apple and the pie
const EFFECTS: [(&str, &[&str]); 23] = [
    ("ARMOR_OF_SALVATION", &["ARMOR_OF_SALVATION_EFFECT"]),
    ("ESSENCE_OF_CELERITY", &["ESSENCE_OF_CELERITY_EFFECT"]),
    ("GRAIL_OF_MIGHT", &["GRAIL_OF_MIGHT_EFFECT"]),
    (
        "HEROES_TRIFECTA",
        &[
            "ARMOR_OF_SALVATION_EFFECT",
            "GRAIL_OF_MIGHT_EFFECT",
            "ESSENCE_OF_CELERITY_EFFECT",
        ],
    ),
    (
        "EMPOWERING_FEAST",
        &[
            "WELL_SUPPLIED",
            "CANDY_APPLE_EFFECT",
            "CANDY_CORN_EFFECT",
            "PIE_INDUCED_ECSTASY",
            "GOLDEN_EGG_EFFECT",
            "BIRTHDAY_CUPCAKE_EFFECT",
        ],
    ),
    ("DRAKE_KABOB", &["DRAKE_SKIN"]),
    ("BOWL_OF_SKALEFIN_SOUP", &["SKALE_VIGOR"]),
    ("PAHNAI_SALAD", &["PAHNAI_SALAD_ITEM_EFFECT"]),
    ("BIRTHDAY_CUPCAKE", &["BIRTHDAY_CUPCAKE_EFFECT"]),
    ("GOLDEN_EGG", &["GOLDEN_EGG_EFFECT"]),
    ("CANDY_APPLE", &["CANDY_APPLE_EFFECT"]),
    ("CANDY_CORN", &["CANDY_CORN_EFFECT"]),
    ("SLICE_OF_PUMPKIN_PIE", &["PIE_INDUCED_ECSTASY"]),
    ("BLUE_ROCK_CANDY", &["BLUE_ROCK_CANDY_RUSH"]),
    ("GREEN_ROCK_CANDY", &["GREEN_ROCK_CANDY_RUSH"]),
    ("RED_ROCK_CANDY", &["RED_ROCK_CANDY_RUSH"]),
    ("WAR_SUPPLIES", &["WELL_SUPPLIED"]),
    ("INFINITE_BIRDS_EYE_COMPASS", &["BIRDS_EYE_VIEW"]),
    ("BIRDS_EYE_COMPASS", &["BIRDS_EYE_VIEW"]),
    ("INFINITE_STALKERS_RATION", &["SEEK_AND_DESTROY"]),
    ("STALKERS_RATION", &["SEEK_AND_DESTROY"]),
    ("SUGARY_BLUE_DRINK", &["SUGAR_JOLT_SHORT"]),
    ("CHOCOLATE_BUNNY", &["SUGAR_JOLT_LONG"]),
];

fn effects_of(item: ModelId) -> Vec<SkillId> {
    let names = EFFECTS
        .iter()
        .find(|(name, _)| ITEMS.id(name) == Some(item));
    let names = match names {
        Some((_, effects)) => effects,
        // Utils-Storage.au3: UseSummoningStone
        None if SUMMONING_STONES.holds(item) => &["SUMMONING_SICKNESS"][..],
        None => &[],
    };
    names.iter().filter_map(|name| SKILLS.id(name)).collect()
}

/// Whether the player has an effect now.
// GWA2.au3: GetEffect
pub fn has_effect(session: &Session, effect: SkillId) -> Result<bool> {
    let effects = session.effects(Member::Player)?;
    Ok(effects.iter().any(|active| active.skill == effect))
}

/// How long an effect still lasts. `None` if it is not there. While it is, never 0: the original found the times of the game
/// not to be exact.
// GWA2.au3: GetEffectTimeRemaining
pub fn effect_time_left(
    session: &Session,
    of: Member,
    effect: SkillId,
) -> Result<Option<Duration>> {
    let effects = session.effects(of)?;
    let Some(active) = effects.iter().find(|active| active.skill == effect) else {
        return Ok(None);
    };
    let skill = session.skill(effect)?;
    let duration = active.duration.unwrap_or_default();
    let end = active.began + skill.activation + skill.aftercast + session.ping()? + duration;
    let left = end.saturating_sub(session.instance_time()?);
    Ok(Some(left.max(Duration::from_millis(1))))
}

/// An item to use, from the first bags. In outposts also from the storage chest, which comes first.
// Utils-Storage.au3: UseItemFromInventory
fn find_to_use(session: &Session, model: ModelId, count: u8) -> Result<Option<Item>> {
    let map = read_patiently(session, || session.map())?;
    if map.instance == Instance::Outpost {
        let all = (1..=21).filter_map(BagIndex::new);
        return Ok(last_of(bags(session, all)?, model));
    }
    find_carried(session, model, count)
}

/// Uses one item of this model. False if there is none in the bags a bot may use, or in the storage chest while in an outpost.
///
/// Checks that one is gone or that an effect began, and sends the command again if not.
// Utils-Storage.au3: UseItemFromInventory, UseItemBySlot, UseConsumable, UseScroll
pub fn use_item(session: &Session, model: ModelId, bag_count: u8) -> Result<bool> {
    let me = read_patiently(session, || session.player())?;
    if me.is_dead() || me.has_no_health() {
        return Err(Error::Failed("a dead player cannot use items".to_owned()));
    }
    let Some(item) = find_to_use(session, model, bag_count)? else {
        return Ok(false);
    };
    let effects = || session.effects(Member::Player);
    let before = read_patiently(session, effects)?;
    // Those of skills come and go all the time and say nothing about the item
    let own = effects_of(model);
    let is_new = |active: &ActiveEffect| {
        let mut old = before.iter();
        own.contains(&active.skill)
            && !old.any(|old| old.skill == active.skill && old.began == active.began)
    };
    let what = format!("using {}", name_of(model));
    send_until(session, &what, &Command::UseItem(item.id), || {
        // Items that can be used without end only show it by their effect
        Ok(effects()?.iter().any(is_new) || has_fewer(session, &item)?)
    })?;
    Ok(true)
}

/// Whether there are fewer pieces of an item than there were. It counts as there while its bag cannot be read.
fn has_fewer(session: &Session, item: &Item) -> Result<bool> {
    let mut is_complete = true;
    for index in (1..=21).filter_map(BagIndex::new) {
        let Some(bag) = session.bag(index)? else {
            continue;
        };
        if let Some((_, now)) = bag.items.iter().find(|(_, now)| now.id == item.id) {
            return Ok(now.quantity < item.quantity);
        }
        is_complete &= bag.is_complete();
    }
    Ok(is_complete)
}

fn name_of(model: ModelId) -> String {
    let name = ITEMS.names(model).next();
    name.map_or_else(|| format!("item {}", model.0), str::to_owned)
}

/// Whether a bot can do without something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Used if it is there.
    Allowed,
    /// The bot does not start without it.
    Required,
}

/// Consumables that a bot can save for a certain part of its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Conset,
    SummoningStone,
}

/// One effect to keep up, and what gives it.
#[derive(Debug)]
struct Boost {
    name: String,
    need: Need,
    /// The first one that is there is used.
    items: Vec<ModelId>,
    /// Empty if they are not known. Then it is used once on each map.
    effects: Vec<SkillId>,
    /// Works on the whole party, so it waits until everyone is alive.
    for_party: bool,
    /// Since its effects were last seen on this map.
    uses: u32,
}

/// Effects that are looked at together.
#[derive(Debug, Default)]
struct Upkeep {
    boosts: Vec<Boost>,
    looked_at: Option<Duration>,
    /// The map and how long the player was there at the last look.
    on_map: Option<(MapId, Duration)>,
}

/// The consumables of a run. Uses them again when their effects end.
#[derive(Debug)]
pub struct Consumables {
    /// Those that the bot asks for.
    bot: Upkeep,
    /// Those that the user wants in every bot.
    always: Upkeep,
    /// Whether, and how much, items against the death penalty are wanted.
    morale: Option<Need>,
    saved: Vec<Saved>,
    bag_count: u8,
}

/// An item whose effects never show up is not used more often than this on one map.
// Utils-Storage.au3: MaintainItemEffects
const MOST_USES: u32 = 3;
// Utils-Storage.au3: MaintainOptionalBoosts
const INTERVAL: Duration = Duration::from_secs(5);
/// Time for all effects of an item to show up, so that nothing else is used for them.
// Utils-Storage.au3: MaintainOptionalBoosts, which waits 750 ms
const EFFECTS_LIMIT: Duration = Duration::from_secs(1);
/// With so many of them, a bot that needs consets can do without.
// SoO.au3: SoOHasEnoughConsets
const TRIFECTAS_FOR_A_RUN: u32 = 3;

/// The items with these names, in this order.
fn named(names: &[&str]) -> Vec<ModelId> {
    names.iter().filter_map(|name| ITEMS.id(name)).collect()
}

impl Upkeep {
    /// Whether everyone is alive, if it is time to look at the effects.
    fn look(&mut self, session: &Session) -> Result<Option<bool>> {
        let now = session.now();
        let is_early = |at| now.saturating_sub(at) < INTERVAL;
        if self.boosts.is_empty() || self.looked_at.is_some_and(is_early) {
            return Ok(None);
        }
        let Some((on_map, is_party_alive)) = passing(look_around(session))?.flatten() else {
            return Ok(None);
        };
        self.looked_at = Some(now);
        let is_new = |(map, time)| map != on_map.0 || time > on_map.1;
        if self.on_map.is_none_or(is_new) {
            for boost in &mut self.boosts {
                boost.uses = 0;
            }
        }
        self.on_map = Some(on_map);
        Ok(Some(is_party_alive))
    }
}

impl Consumables {
    /// Nothing is used until it is added. `bag_count` is how many of the bags the bot may use.
    pub fn new(bag_count: u8) -> Self {
        Self {
            bot: Upkeep::default(),
            always: Upkeep::default(),
            morale: None,
            saved: Vec::new(),
            bag_count,
        }
    }

    /// Armor of Salvation, Essence of Celerity and Grail of Might.
    // Utils-Storage.au3: UseConset
    pub fn conset(self, need: Need) -> Self {
        CONSETS
            .models()
            .fold(self, |all, item| all.item(item, need))
    }

    /// The Legionnaire Summoning Crystal, or else any other stone but the one that calls a merchant.
    // Utils-Storage.au3: UseSummoningStone
    pub fn summoning_stone(mut self, need: Need) -> Self {
        let is_named = |model, name| ITEMS.id(name) == Some(model);
        let mut items: Vec<_> = SUMMONING_STONES
            .models()
            .filter(|&model| !is_named(model, "MERCHANT_SUMMON"))
            .collect();
        items.sort_by_key(|&model| !is_named(model, "LEGIONNAIRE_SUMMONING_CRYSTAL"));
        self.bot.boosts.push(Boost {
            name: "a summoning stone".to_owned(),
            need,
            items,
            effects: SKILLS.id("SUMMONING_SICKNESS").into_iter().collect(),
            for_party: false,
            uses: 0,
        });
        self
    }

    /// Any other consumable. One whose effect is not known is used once on each map.
    pub fn item(mut self, item: ModelId, need: Need) -> Self {
        let is_trifecta = ITEMS.id("HEROES_TRIFECTA") == Some(item);
        self.bot.boosts.push(Boost {
            name: name_of(item),
            need,
            items: vec![item],
            effects: effects_of(item),
            for_party: CONSETS.holds(item) || is_trifecta,
            uses: 0,
        });
        self
    }

    /// A Heroes' Trifecta, which has the effects of all three consets, in every bot.
    // Utils-Storage.au3: MaintainOptionalBoosts, and the two below
    pub fn trifecta(self) -> Self {
        self.always("Heroes' Trifecta", &["HEROES_TRIFECTA"], true)
    }

    /// An Empowering Feast, in every bot.
    pub fn feast(self) -> Self {
        self.always("Empowering Feast", &["EMPOWERING_FEAST"], false)
    }

    /// Bird's Eye Compass and Stalker's Ration, in every bot. Those that are never used up go first.
    pub fn scouting_items(self) -> Self {
        let compass = ["INFINITE_BIRDS_EYE_COMPASS", "BIRDS_EYE_COMPASS"];
        let ration = ["INFINITE_STALKERS_RATION", "STALKERS_RATION"];
        self.always("Bird's Eye Compass", &compass, false).always(
            "Stalker's Ration",
            &ration,
            false,
        )
    }

    fn always(mut self, name: &str, items: &[&str], for_party: bool) -> Self {
        let items = named(items);
        self.always.boosts.push(Boost {
            name: name.to_owned(),
            need: Need::Allowed,
            effects: items.first().map_or(Vec::new(), |item| effects_of(*item)),
            items,
            for_party,
            uses: 0,
        });
        self
    }

    /// Items against the death penalty, for [`Self::raise_morale`].
    pub fn morale(mut self, need: Need) -> Self {
        self.morale = Some(need);
        self
    }

    /// From now on these are not used, and all others are. What works already goes on.
    // Froggy.au3: UseConset only in the dungeon, and UseSummoningStone only at the boss
    pub fn save(&mut self, saved: Vec<Saved>) {
        self.saved = saved;
        // At the next look, however soon it comes
        self.bot.looked_at = None;
    }

    /// Uses items against the death penalty as [`raise_morale`], if they were added. False if somebody still has one.
    pub fn raise_morale(&self, session: &Session) -> Result<bool> {
        match self.morale {
            Some(_) => raise_morale(session, self.bag_count),
            None => Ok(lowest(session)?.is_none()),
        }
    }

    /// Uses a Powerstone of Courage, if items against the death penalty were added. It revives the party and takes away its
    /// death penalty. False if there is none, or if they are not wanted.
    // SoO.au3: SoOUsePowerstoneOfCourage, which counts it as used even if nothing came of it
    pub fn use_powerstone(&self, session: &Session) -> Result<bool> {
        match ITEMS.id("POWERSTONE_OF_COURAGE") {
            Some(stone) if self.morale.is_some() => use_item(session, stone, self.bag_count),
            _ => Ok(false),
        }
    }

    /// What a bot needs and the character does not have. Ask before a run.
    ///
    /// Only the bags count: what is in the storage chest is not there in the field.
    pub fn missing(&self, session: &Session) -> Result<Vec<String>> {
        let bags = carried_bags(session, self.bag_count)?;
        let items = bags.iter().flat_map(|bag| &bag.items);
        let there: HashSet<_> = items.map(|(_, item)| item.model).collect();
        let required = self
            .bot
            .boosts
            .iter()
            .filter(|boost| boost.need == Need::Required);
        let has_trifectas = self.has_trifectas(&bags);
        let required =
            required.filter(|boost| !(has_trifectas && boost.kind() == Some(Saved::Conset)));
        let mut missing: Vec<_> = required
            .filter(|boost| !boost.items.iter().any(|item| there.contains(item)))
            .map(|boost| boost.name.clone())
            .collect();
        let mut for_morale = TEAM_MORALE.models().chain(OWN_MORALE.models());
        if self.morale == Some(Need::Required) && !for_morale.any(|item| there.contains(&item)) {
            missing.push("something against the death penalty".to_owned());
        }
        Ok(missing)
    }

    /// Whether the user permits Heroes' Trifectas, and there are enough of them for a run.
    fn has_trifectas(&self, bags: &[Bag]) -> bool {
        let trifecta = ITEMS.id("HEROES_TRIFECTA");
        let mut always = self.always.boosts.iter().flat_map(|boost| &boost.items);
        if !always.any(|item| Some(*item) == trifecta) {
            return false;
        }
        let items = bags.iter().flat_map(|bag| &bag.items);
        let trifectas = items.filter(|(_, item)| Some(item.model) == trifecta);
        trifectas.map(|(_, item)| item.quantity).sum::<u32>() >= TRIFECTAS_FOR_A_RUN
    }

    /// Uses everything whose effect is not there. Call it at the start and between the steps of a run: it looks at most every 5
    /// seconds, and only in explorable areas while the player is alive.
    ///
    /// What has run out is only a warning, also if it was required at the start.
    // Utils-Storage.au3: MaintainOptionalBoosts, MaintainItemEffects
    pub fn keep_up(&mut self, session: &Session) -> Result<()> {
        let is_party_alive = self.bot.look(session)?;
        if is_party_alive.is_some() {
            // A Trifecta goes before consets, and a feast before a cupcake
            // Utils-Storage.au3: UseConset
            self.always.looked_at = None;
        }
        self.keep_up_always(session)?;
        let Some(is_party_alive) = is_party_alive else {
            return Ok(());
        };
        for boost in &mut self.bot.boosts {
            let is_saved = boost.kind().is_some_and(|kind| self.saved.contains(&kind));
            if !is_saved && (!boost.for_party || is_party_alive) {
                boost.keep_up(session, self.bag_count)?;
            }
        }
        Ok(())
    }

    /// The same, but only for what the user wants in every bot. Can be called at each step.
    // Utils.au3: MoveTo
    pub fn keep_up_always(&mut self, session: &Session) -> Result<()> {
        let Some(is_party_alive) = self.always.look(session)? else {
            return Ok(());
        };
        for boost in &mut self.always.boosts {
            if !boost.for_party || is_party_alive {
                boost.keep_up(session, self.bag_count)?;
            }
        }
        Ok(())
    }
}

/// `None` for something that cannot be read at the moment. The next look comes soon.
fn passing<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Err(error) if error.is_passing() => Ok(None),
        result => result.map(Some),
    }
}

/// The map, the time spent there, and whether everyone is alive. `None` where nothing should be used.
fn look_around(session: &Session) -> Result<Option<((MapId, Duration), bool)>> {
    let map = session.map()?;
    let me = session.player()?;
    if map.instance != Instance::Explorable || me.is_dead() || me.has_no_health() {
        return Ok(None);
    }
    let agents = session.agents()?;
    // Utils-Agents.au3: CountAliveHeroes, compared with GetHeroCount
    let is_alive = session.party()?.heroes.iter().all(|hero| {
        let mut agents = agents.iter();
        agents.any(|agent| Some(agent.id) == hero.agent && !agent.is_dead())
    });
    Ok(Some(((map.id, session.instance_time()?), is_alive)))
}

impl Boost {
    fn kind(&self) -> Option<Saved> {
        let item = *self.items.first()?;
        match () {
            () if CONSETS.holds(item) => Some(Saved::Conset),
            () if SUMMONING_STONES.holds(item) => Some(Saved::SummoningStone),
            () => None,
        }
    }

    /// Not all effects of an item show up at the same moment.
    fn wait_for_effects(&self, session: &Session) -> Result<()> {
        if self.effects.len() < 2 {
            return Ok(());
        }
        let are_there = || {
            let there = session.effects(Member::Player)?;
            let is_there = |effect: &SkillId| there.iter().any(|active| active.skill == *effect);
            Ok(self.effects.iter().all(is_there))
        };
        let pause = Duration::from_millis(100);
        match session.wait_until("the effects", EFFECTS_LIMIT, pause, are_there) {
            Err(Error::Timeout { .. }) => Ok(()),
            result => result,
        }
    }

    fn keep_up(&mut self, session: &Session, bag_count: u8) -> Result<()> {
        if self.uses >= MOST_USES {
            return Ok(());
        }
        if self.effects.is_empty() && self.uses > 0 {
            return Ok(());
        }
        let Some(there) = passing(session.effects(Member::Player))? else {
            return Ok(());
        };
        let is_there = |effect: &&SkillId| there.iter().any(|active| active.skill == **effect);
        let count = self.effects.iter().filter(is_there).count();
        if count == self.effects.len() && count > 0 {
            self.uses = 0;
            return Ok(());
        }
        // Used already, and some of the effects are there: another one would be wasted before they end
        if self.uses > 0 && count > 0 {
            self.uses = 1;
            return Ok(());
        }
        for item in &self.items {
            match use_item(session, *item, bag_count) {
                Ok(false) => {}
                Ok(true) => {
                    session.info(format!("Used {}", name_of(*item)));
                    self.uses += 1;
                    return self.wait_for_effects(session);
                }
                // Tried again at the next look, but not for ever
                Err(Error::CommandLost(what)) => {
                    session.warn(format!("Nothing came of {what}"));
                    self.uses += 1;
                    return Ok(());
                }
                Err(error) => return passing(Err(error)).map(|_: Option<()>| ()),
            }
        }
        session.warn(format!("There is no {} in the bags", self.name));
        self.uses = MOST_USES;
        Ok(())
    }
}

/// Uses items against the death penalty until nobody has one: heroes first, then the player. False if there are none left, or
/// if one did not help.
///
/// For the player, those that work only on itself are used first.
// Utils-Storage.au3: UseMoraleConsumableIfNeeded. Utils-Agents.au3: GetTeamMemberWithTooMuchMalus
pub fn raise_morale(session: &Session, bag_count: u8) -> Result<bool> {
    while let Some((member, morale)) = lowest(session)? {
        let own = OWN_MORALE.models().filter(|_| member == Member::Player);
        let mut is_used = false;
        for item in own.chain(TEAM_MORALE.models()) {
            if use_item(session, item, bag_count)? {
                is_used = true;
                break;
            }
        }
        if !is_used {
            return Ok(false);
        }
        let look = || Ok(session.morale(member)? > morale);
        let limit = Duration::from_secs(2);
        match session.wait_until("morale", limit, Duration::from_millis(100), look) {
            // The original would use up all of them
            Err(Error::Timeout { .. }) => return Ok(false),
            result => result?,
        }
    }
    Ok(true)
}

/// The last one of the party with a death penalty.
fn lowest(session: &Session) -> Result<Option<(Member, i32)>> {
    let (party, agents) = read_patiently(session, || Ok((session.party()?, session.agents()?)))?;
    let heroes = (1..=7).filter_map(HeroIndex::new).zip(&party.heroes);
    // Those of other players cannot be read
    let mine = heroes.filter(|(_, hero)| {
        let mut agents = agents.iter();
        agents.any(|agent| Some(agent.id) == hero.agent && agent.is_mine())
    });
    let mine: Vec<_> = mine.map(|(index, _)| Member::Hero(index)).collect();
    for member in mine.into_iter().rev().chain([Member::Player]) {
        let morale = read_patiently(session, || session.morale(member))?;
        if morale < 0 {
            return Ok(Some((member, morale)));
        }
    }
    Ok(None)
}

/// Eats something that makes faster in towns, if the player is in one and has it. False if there is none.
// Utils-Storage.au3: UseCitySpeedBoost
pub fn use_speed_boost(session: &Session, bag_count: u8) -> Result<bool> {
    let map = read_patiently(session, || session.map())?;
    if map.instance != Instance::Outpost {
        return Ok(false);
    }
    let items = ["SUGARY_BLUE_DRINK", "CHOCOLATE_BUNNY"].map(|name| ITEMS.id(name));
    let active = read_patiently(session, || session.effects(Member::Player))?;
    for item in items.iter().flatten() {
        let effects = effects_of(*item);
        if active.iter().any(|active| effects.contains(&active.skill)) {
            return Ok(true);
        }
    }
    for item in items.iter().flatten() {
        if use_item(session, *item, bag_count)? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::ALL_BAGS;
    use crate::wait::tests::{count, play};
    use gw_core::{HeroId, Position};
    use gw_sim::{Character, Map, Scenario, Sim, SimSkill, Stuff, ms};

    // GWA2_ID_Items.au3 and GWA2_ID_Skills.au3
    const CUPCAKE: ModelId = ModelId(22269);
    const CUPCAKE_EFFECT: SkillId = SkillId(1945);
    const FEAST: ModelId = ModelId(38618);
    const FEAST_EFFECTS: [u32; 6] = [3174, 2605, 2604, 2649, 1934, 1945];
    const LEGIONNAIRE: ModelId = ModelId(37810);
    const TENGU: ModelId = ModelId(30209);
    const SICKNESS: SkillId = SkillId(2886);

    const FIELD: MapId = MapId(200);
    const TOWN: MapId = MapId(1);

    fn start() -> Position {
        Position::new(0.0, 0.0)
    }

    fn in_the_field() -> Scenario {
        Scenario::new(Map::explorable(FIELD, start())).map(Map::outpost(TOWN, start()))
    }

    fn cupcakes(number: u32, time: Duration) -> Stuff {
        Stuff::new(CUPCAKE)
            .stack(number)
            .effect(CUPCAKE_EFFECT, time)
    }

    fn left(sim: &Sim, item: ModelId) -> u32 {
        sim.world(|world| world.carried(item))
    }

    fn uses(sim: &Sim) -> usize {
        count(sim, |command| matches!(command, Command::UseItem(_)))
    }

    /// Calls it often for this long, as a bot between its steps.
    fn keep_up_for(consumables: &mut Consumables, session: &Session, time: Duration) {
        let end = session.now() + time;
        while session.now() < end {
            consumables.keep_up(session).unwrap();
            session.sleep(ms(200)).unwrap();
        }
    }

    #[test]
    fn is_used_again_only_when_the_effect_has_ended() {
        let sim = in_the_field().carries(cupcakes(5, ms(60_000))).start();
        let session = play(&sim);
        let mut all = Consumables::new(ALL_BAGS).item(CUPCAKE, Need::Allowed);
        keep_up_for(&mut all, &session, ms(55_000));
        assert_eq!(left(&sim, CUPCAKE), 4);
        keep_up_for(&mut all, &session, ms(20_000));
        assert_eq!(left(&sim, CUPCAKE), 3);
        assert_eq!(uses(&sim), 2);
    }

    #[test]
    fn a_lost_use_is_sent_again_and_only_one_piece_is_gone() {
        let sim = in_the_field().carries(cupcakes(5, ms(60_000))).start();
        sim.world(|world| world.lose_next(1));
        assert_eq!(use_item(&play(&sim), CUPCAKE, ALL_BAGS), Ok(true));
        assert_eq!((left(&sim, CUPCAKE), uses(&sim)), (4, 2));

        sim.world(|world| world.lose_next(99));
        let lost = use_item(&play(&sim), CUPCAKE, ALL_BAGS);
        assert!(matches!(lost, Err(Error::CommandLost(_))), "{lost:?}");
    }

    #[test]
    fn the_effect_of_a_skill_does_not_hide_a_lost_use() {
        let sim = in_the_field().carries(cupcakes(5, ms(60_000))).start();
        sim.world(|world| {
            world.lose_next(1);
            world.after(ms(200), |world| world.give_effect(SkillId(100), ms(5_000)));
        });
        assert_eq!(use_item(&play(&sim), CUPCAKE, ALL_BAGS), Ok(true));
        assert_eq!((left(&sim, CUPCAKE), uses(&sim)), (4, 2));
    }

    #[test]
    fn what_never_gives_its_effect_is_used_three_times_on_a_map() {
        let sim = in_the_field().carries(Stuff::new(CUPCAKE).stack(9)).start();
        let session = play(&sim);
        let mut all = Consumables::new(ALL_BAGS).item(CUPCAKE, Need::Allowed);
        keep_up_for(&mut all, &session, ms(60_000));
        assert_eq!(left(&sim, CUPCAKE), 6);
        // The same map entered again
        sim.world(|world| world.change_map(FIELD));
        keep_up_for(&mut all, &session, ms(60_000));
        assert_eq!(left(&sim, CUPCAKE), 3);
    }

    // As in the original, which uses another feast as soon as one of its effects has ended
    #[test]
    fn a_feast_is_used_again_when_one_effect_ends_but_not_when_one_never_came() {
        for (effects, uses_in_all) in [(6, 2), (5, 1)] {
            let mut feast = Stuff::new(FEAST).stack(5);
            let times = [20, 40, 40, 40, 40, 40];
            for (effect, time) in FEAST_EFFECTS.into_iter().zip(times).take(effects) {
                feast = feast.effect(SkillId(effect), Duration::from_secs(time));
            }
            let sim = in_the_field().carries(feast).start();
            let session = play(&sim);
            let mut all = Consumables::new(ALL_BAGS).item(FEAST, Need::Allowed);
            keep_up_for(&mut all, &session, ms(18_000));
            assert_eq!(left(&sim, FEAST), 4);
            keep_up_for(&mut all, &session, ms(15_000));
            assert_eq!(uses(&sim), uses_in_all, "{effects} effects");
        }
    }

    #[test]
    fn required_items_are_missing_until_they_are_carried() {
        let wanted = || {
            Consumables::new(ALL_BAGS)
                .conset(Need::Required)
                .summoning_stone(Need::Allowed)
                .item(CUPCAKE, Need::Required)
        };
        let grail = ITEMS.id("GRAIL_OF_MIGHT").unwrap();
        // The storage chest does not count
        let town = Scenario::new(Map::outpost(TOWN, start()))
            .carries(Stuff::new(grail))
            .stores(cupcakes(1, ms(1_000)));
        let sim = town.start();
        let missing = wanted().missing(&play(&sim)).unwrap();
        let expected = [
            "ESSENCE_OF_CELERITY",
            "ARMOR_OF_SALVATION",
            "BIRTHDAY_CUPCAKE",
        ];
        assert_eq!(missing, expected);
    }

    #[test]
    fn without_the_item_nothing_happens() {
        let sim = in_the_field().start();
        let session = play(&sim);
        assert_eq!(use_item(&session, CUPCAKE, ALL_BAGS), Ok(false));
        let mut all = Consumables::new(ALL_BAGS).conset(Need::Allowed);
        keep_up_for(&mut all, &session, ms(20_000));
        assert_eq!(uses(&sim), 0);
    }

    #[test]
    fn nothing_is_used_in_towns_or_by_the_dead() {
        let sim = in_the_field()
            .carries(cupcakes(5, ms(60_000)))
            .at(ms(0), |world| world.kill_player())
            .start();
        let session = play(&sim);
        let mut all = Consumables::new(ALL_BAGS).item(CUPCAKE, Need::Allowed);
        keep_up_for(&mut all, &session, ms(10_000));
        let dead = use_item(&session, CUPCAKE, ALL_BAGS);
        assert!(matches!(dead, Err(Error::Failed(_))), "{dead:?}");
        sim.world(|world| world.change_map(TOWN));
        keep_up_for(&mut all, &session, ms(20_000));
        assert_eq!(uses(&sim), 0);
    }

    #[test]
    fn a_conset_waits_until_everyone_is_alive() {
        let grail = ITEMS.id("GRAIL_OF_MIGHT").unwrap();
        let grails = Stuff::new(grail)
            .stack(2)
            .effect(SkillId(2521), ms(600_000));
        let sim = in_the_field()
            .hero(HeroId(25), Character::new())
            .hero(
                HeroId(24),
                Character::new().skill(SimSkill::revive(791).range(200.0)),
            )
            .carries(grails)
            .start();
        let session = play(&sim);
        let hero = sim.world(|world| world.heroes())[0].id;
        sim.world(|world| world.kill(hero));
        session.sleep(ms(500)).unwrap();
        let mut all = Consumables::new(ALL_BAGS).conset(Need::Allowed);
        all.keep_up(&session).unwrap();
        assert_eq!(uses(&sim), 0);
        keep_up_for(&mut all, &session, ms(15_000));
        assert_eq!(left(&sim, grail), 1);
    }

    #[test]
    fn the_crystal_comes_before_other_stones_and_never_during_the_sickness() {
        let sickness = |stuff: Stuff| stuff.effect(SICKNESS, ms(30_000));
        let sim = in_the_field()
            .carries(sickness(Stuff::new(TENGU).stack(3)))
            .carries(sickness(Stuff::new(LEGIONNAIRE)).lasting())
            .start();
        let session = play(&sim);
        let mut all = Consumables::new(ALL_BAGS).summoning_stone(Need::Allowed);
        keep_up_for(&mut all, &session, ms(25_000));
        assert_eq!((left(&sim, TENGU), uses(&sim)), (3, 1));

        let sim = in_the_field()
            .carries(sickness(Stuff::new(TENGU).stack(3)))
            .start();
        let mut all = Consumables::new(ALL_BAGS).summoning_stone(Need::Allowed);
        keep_up_for(&mut all, &play(&sim), ms(25_000));
        assert_eq!(left(&sim, TENGU), 2);
    }

    #[test]
    fn what_is_saved_is_used_as_soon_as_the_bot_says_so() {
        let grail = ITEMS.id("GRAIL_OF_MIGHT").unwrap();
        let sim = in_the_field()
            .carries(Stuff::new(grail).effect(SkillId(2521), ms(600_000)))
            .carries(Stuff::new(TENGU).effect(SICKNESS, ms(600_000)))
            .start();
        let session = play(&sim);
        let mut all = Consumables::new(ALL_BAGS)
            .conset(Need::Allowed)
            .summoning_stone(Need::Allowed);
        let there = || (left(&sim, grail), left(&sim, TENGU));
        all.save(vec![Saved::Conset, Saved::SummoningStone]);
        keep_up_for(&mut all, &session, ms(12_000));
        assert_eq!(there(), (1, 1));
        all.save(vec![Saved::SummoningStone]);
        all.keep_up(&session).unwrap();
        assert_eq!(there(), (0, 1));
        all.save(Vec::new());
        all.keep_up(&session).unwrap();
        assert_eq!(there(), (0, 0));
    }

    #[test]
    fn morale_is_only_raised_if_that_is_permitted() {
        let clover = ITEMS.id("FOUR_LEAF_CLOVER").unwrap();
        let clovers = Stuff::new(clover).stack(5).raises_morale(5, true);
        let sim = in_the_field().carries(clovers).start();
        sim.world(|world| world.set_morale(Member::Player, -10));
        let session = play(&sim);
        let all = Consumables::new(ALL_BAGS);
        assert_eq!(all.raise_morale(&session), Ok(false));
        assert_eq!(left(&sim, clover), 5);
        assert_eq!(all.morale(Need::Allowed).raise_morale(&session), Ok(true));
        assert_eq!(left(&sim, clover), 3);

        let stone = ITEMS.id("POWERSTONE_OF_COURAGE").unwrap();
        let stones = Stuff::new(stone).stack(2).raises_morale(100, true);
        let with_stones = in_the_field().carries(stones).start();
        let all = Consumables::new(ALL_BAGS);
        assert_eq!(all.use_powerstone(&play(&with_stones)), Ok(false));
        let all = all.morale(Need::Allowed);
        assert_eq!(all.use_powerstone(&play(&with_stones)), Ok(true));
        assert_eq!(left(&with_stones, stone), 1);

        let all = Consumables::new(ALL_BAGS).morale(Need::Required);
        assert_eq!(all.missing(&session).unwrap(), [""; 0]);
        let without = in_the_field().start();
        assert_eq!(all.missing(&play(&without)).unwrap().len(), 1);
    }

    #[test]
    fn stop_ends_the_wait_for_an_effect() {
        let control = gw_core::Control::new();
        let button = control.clone();
        let sim = in_the_field()
            .carries(cupcakes(5, ms(60_000)))
            .at(ms(1_000), move |_| button.stop())
            .start();
        sim.world(|world| world.lose_next(99));
        let session = Session::new(&sim, control, 1, |_| {});
        assert_eq!(use_item(&session, CUPCAKE, ALL_BAGS), Err(Error::Stopped));
        assert!(session.now() < ms(1_100));
    }

    #[test]
    fn morale_is_raised_for_heroes_first() {
        let named = |name| ITEMS.id(name).unwrap();
        let (clover, jelly) = (named("FOUR_LEAF_CLOVER"), named("REFINED_JELLY"));
        let sim = in_the_field()
            .hero(HeroId(25), Character::new())
            .carries(Stuff::new(clover).stack(5).raises_morale(5, true))
            .carries(Stuff::new(jelly).stack(5).raises_morale(5, false))
            .start();
        let hero = Member::Hero(HeroIndex::new(1).unwrap());
        sim.world(|world| {
            world.set_morale(Member::Player, -15);
            world.set_morale(hero, -10);
        });
        let session = play(&sim);
        assert_eq!(raise_morale(&session, ALL_BAGS), Ok(true));
        // Two for everyone, then one more for the player alone
        assert_eq!((left(&sim, clover), left(&sim, jelly)), (3, 4));

        // Not enough for the heroes, who cannot use the other ones
        sim.world(|world| world.set_morale(hero, -60));
        assert_eq!(raise_morale(&session, ALL_BAGS), Ok(false));
        assert_eq!((left(&sim, clover), left(&sim, jelly)), (0, 4));
    }

    #[test]
    fn what_does_not_help_is_not_used_up() {
        let clover = ITEMS.id("FOUR_LEAF_CLOVER").unwrap();
        let sim = in_the_field().carries(Stuff::new(clover).stack(5)).start();
        sim.world(|world| world.set_morale(Member::Player, -15));
        assert_eq!(raise_morale(&play(&sim), ALL_BAGS), Ok(false));
        assert_eq!(left(&sim, clover), 4);
    }

    #[test]
    fn a_speed_boost_comes_from_the_storage_chest_too() {
        let drink = ITEMS.id("SUGARY_BLUE_DRINK").unwrap();
        let jolt = SKILLS.id("SUGAR_JOLT_SHORT").unwrap();
        let drinks = Stuff::new(drink).stack(5).effect(jolt, ms(60_000));
        let sim = Scenario::new(Map::outpost(TOWN, start()))
            .stores(drinks)
            .start();
        let session = play(&sim);
        assert_eq!(use_speed_boost(&session, ALL_BAGS), Ok(true));
        assert_eq!(use_speed_boost(&session, ALL_BAGS), Ok(true));
        assert_eq!(uses(&sim), 1);
    }

    #[test]
    fn the_time_left_is_never_0_while_the_effect_is_there() {
        let sim = in_the_field()
            .player(
                Character::new().skill(
                    SimSkill::heal(CUPCAKE_EFFECT.0, 1)
                        .activation(ms(1_000))
                        .aftercast(ms(750)),
                ),
            )
            .carries(cupcakes(1, ms(60_000)))
            .start();
        let session = play(&sim);
        let left = || effect_time_left(&session, Member::Player, CUPCAKE_EFFECT);
        assert_eq!(left(), Ok(None));
        session.sleep(ms(10_000)).unwrap();
        let item = find_carried(&session, CUPCAKE, ALL_BAGS).unwrap().unwrap();
        session.send(Command::UseItem(item.id)).unwrap();
        session.sleep(ms(20_050)).unwrap();
        // 60 s less 20 s, and the 1.75 s of the skill and 50 ms of the ping that the original adds
        let time = left().unwrap().unwrap();
        assert!((ms(41_790)..=ms(41_810)).contains(&time), "{time:?}");
    }
}
