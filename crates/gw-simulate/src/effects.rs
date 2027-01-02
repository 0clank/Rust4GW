//! Turns what the database says about a skill into what the simulation does with it.

use std::time::Duration;

use gw_core::{SkillId, range};
use gw_record::world::{Amount, Effect, Skill};
use gw_sim::SimSkill;
use gw_sim::fight::{
    Against, Aim, Condition, DamageKind, Deed, Does, Fighter, Gives, Guard, OnlyIf, SkillKind,
    Spirit, Stay, To, When, While, ZoneFor,
};
use gw_sim::skills;

use super::bonuses::{DIVINE_FAVOR, SPAWNING_POWER};
use super::boss_skills;
use super::caster_skills;
use super::creature_skills;
use super::minions;
use super::more_effects::{doubles_favor, is_while_used};
use super::pets;
use super::single_skills;
use super::summons;
use super::weapon_fighters;
use super::weapons;
use super::words::condition;

/// Something that stays without the database saying how long.
pub const UNTIL_REMOVED: Duration = Duration::from_secs(600);
/// Of the damage of the target. https://wiki.guildwars.com/wiki/Energy_Surge
const PART_FOR_OTHERS: f32 = 0.75;

/// Their armor counts by itself. That of Shadowy Burden, Barbed Arrows and Healing Signet is read elsewhere.
// https://wiki.guildwars.com/wiki/Armor_calculation
const SPECIAL_ARMOR: [&str; 3] = [
    "\"I Am Unstoppable!\"",
    "Illusionary Weaponry",
    "Mantra of Signets",
];

/// Skills without a weapon that are projectiles and need a clear line of sight. https://wiki.guildwars.com/wiki/Projectile_spell
const EASY_TO_INTERRUPT: [&str; 3] = [
    "easily interrupted",
    "this attack is easily interrupted",
    "this spell is easily interrupted",
];
const PROJECTILES: [&str; 23] = [
    "Corsair's Net",
    "Crippling Dagger",
    "Dancing Daggers",
    "Disrupting Dagger",
    "Ebon Hawk",
    "Fireball",
    "Flare",
    "Glowstone",
    "Ice Spear",
    "Lava Arrows",
    "Lightning Bolt",
    "Lightning Javelin",
    "Lightning Orb",
    "Phoenix",
    "Shard Storm",
    "Shock Arrow",
    "Sky Net",
    "Snaring Web",
    "Spear of Light",
    "Stone Daggers",
    "Stoning",
    "Vial of Purified Water",
    "Water Trident",
];

/// Their user goes on when the target dies, because they are for the place where it is. All but Panic are from
/// https://wiki.guildwars.com/wiki/Fail. Recorded foes finished 56 Panics whose target had died.
const FOR_PLACE: [&str; 32] = [
    "Breath of Fire",
    "Celestial Storm",
    "Chaos Storm",
    "Churning Earth",
    "Deep Freeze",
    "Defile Enchantments",
    "Desecrate Enchantments",
    "Dragon's Stomp",
    "Earthquake",
    "Eruption",
    "Feast of Corruption",
    "Fire Storm",
    "Fireball",
    "Ice Spikes",
    "Icicles",
    "Maelstrom",
    "Meteor",
    "Meteor Shower",
    "Panic",
    "Phoenix",
    "Plague Sending",
    "Ray of Judgment",
    "Rodgort's Invocation",
    "Rust",
    "Sandstorm",
    "Savannah Heat",
    "Searing Flames",
    "Searing Heat",
    "Shadow of Fear",
    "Snow Storm",
    "Spirit Rift",
    "Unsteady Ground",
];
/// What they do more under some condition comes in one hit or heal with the rest. In recordings each use of the first three did so, but
/// Mind Burn, Mind Freeze, Aftershock and Wielder's Boon came twice. The wiki tells it only of the last one. Banish deals double damage.
const IN_ONE: [&str; 4] = [
    "Channeled Strike",
    "Signet of Rejuvenation",
    "Word of Healing",
    "Banish",
];

/// They give health without healing: nothing makes it more or less, and spirits get it too. From the texts of the skills and
/// https://wiki.guildwars.com/wiki/Health_gain, without those that heal by their text (Adoration, Healing Hands and Vital Boon). The
/// pages of Taste of Pain and Way of Perfection say that they give health "contrary to the concise description". Of Blood Bond only the health for hits is like that. Recorded spirits got theirs each time.
const GIVES_HEALTH: [&str; 45] = [
    "\"Fall Back!\"",
    "\"Help!\"",
    "\"I'll Be Back!\"",
    "\"Incoming!\"",
    "\"Victory Is Mine!\"",
    "Abaddon's Favor",
    "Animate Vampiric Horror",
    "Aria of Restoration",
    "Ballad of Restoration",
    "Caretaker's Charge",
    "Chomp",
    "Consume Corpse",
    "Consume Torment",
    "Death's Retreat",
    "Divert Hexes",
    "Drain Enchantment",
    "Drain Minion",
    "Generous Was Tsungrai",
    "Healing Seed",
    "Hunger of the Lich",
    "Inner Fire",
    "Junundu Wail",
    "Live Vicariously",
    "Mystic Vigor",
    "Nibble",
    "Pious Renewal",
    "Pious Restoration",
    "Predator's Pounce",
    "Predatory Season",
    "Renewing Escape",
    "Sacrifice Pawn",
    "Sadist's Signet",
    "Second Wind",
    "Siege Devourer Feast",
    "Signet of Lost Souls",
    "Song of Restoration",
    "Soul Feast",
    "Spirit Light Weapon",
    "Spirit World Retreat",
    "Star Servant",
    "Stout-Hearted",
    "Taste of Pain",
    "Twin Moon Sweep",
    "Victorious Sweep",
    "Way of Perfection",
];

/// The kind of a skill that is a disguise.
pub const FORM: &str = "form";

const DEATH_MAGIC: &str = "Death Magic";

/// Words of the database.
const UNENCHANTED: &str = "you are not enchanted";
const STANDING: &str = "while not moving";
const CREATION: &str = "you create a creature";
const ALLY_HITS: &str = "ally hits a hexed foe";
/// https://wiki.guildwars.com/wiki/Area_of_effect
pub const NEARBY_IS_LESS: [&str; 15] = [
    "Aftershock",
    "Dragon's Stomp",
    "Earthquake",
    "Flame Burst",
    "Frozen Burst",
    "Gust",
    "Healing Ribbon",
    "Incendiary Bonds",
    "Liquid Flame",
    "Phoenix",
    "Rodgort's Invocation",
    "Shatterstone",
    "Stone Sheath",
    "Winds of Disenchantment",
    "Whirlwind",
];
/// What they do for their user goes by the foe that is the target, although the game lets them be used without one.
/// Ride the Lightning may also be used on an ally, and Saltspray Dragons did so in 2 of 17 recorded cases.
const NEED_A_FOE: [&str; 4] = [
    "\"Victory Is Mine!\"",
    "\"You Will Die!\"",
    "Ride the Lightning",
    "Strike as One",
];
/// The numbers of the game do not tell that they are used on an ally.
const FOR_AN_ALLY: [&str; 4] = ["Double Dragon", "Gust", "Mirror of Ice", "Stone Sheath"];
/// "Must strike a knocked-down foe", which the database has only for what they do besides an attack.
// https://wiki.guildwars.com/wiki/Falling_Spider and https://wiki.guildwars.com/wiki/Falling_Lotus_Strike
const MISS_WHO_STANDS: [&str; 2] = ["Falling Spider", "Falling Lotus Strike"];
/// Destroys the spirit that it touches.
const TOUCHES_SPIRIT: &str = "Spirit to Flesh";
/// Those of the whole party near its user, so it needs no target.
// https://wiki.guildwars.com/wiki/Revive_Animal
const REVIVES_PETS: &str = "Revive Animal";
pub const HALF_RANGE: [&str; 2] = [
    "this spell has half the normal range",
    "attack has half normal bow range",
];
/// The rank of what goes by no attribute but by the level of whoever has it, asked for like that of an attribute. With it the numbers
/// of the game give what the wiki has for foes of these levels.
pub const HALF_THE_LEVEL: &str = "half the level";
/// Of the energy that the nearest spirit loses.
pub const DRAINS_SPIRIT: &str = "percent of the spirit's energy that you gain";
const COVERS_ADJACENT: &str = "hex also covers foes adjacent to target";

/// As Afflicted do when they die. The numbers of the game are for a rank, and half the level fits the damage that
/// https://wiki.guildwars.com/wiki/Afflicted_Soul_Explosion has for each level: 90 at 24 and 105 at 28.
pub fn explodes(fighter: Fighter, level: u8) -> Fighter {
    const AFFLICTED_SOUL_EXPLOSION: SkillId = SkillId(1176);
    match skills::numbers(AFFLICTED_SOUL_EXPLOSION) {
        Some(it) => {
            let points = skills::at_rank(it.scale, u32::from(level) / 2);
            fighter.explodes(points, it.area)
        }
        None => fighter,
    }
}

/// A skill for the simulation, and what of it is not simulated.
pub struct Read {
    pub skill: SimSkill,
    pub missing: Vec<String>,
}

/// How many percent longer weapon spells stay.
// https://wiki.guildwars.com/wiki/Spawning_Power
pub fn longer_weapons(spawning_power: u32) -> u32 {
    4 * spawning_power
}

/// With how far the weapon reaches. `None` if the game has no such skill.
pub fn read(id: u32, skill: &Skill, rank_of: impl Fn(&str) -> u32, reach: f32) -> Option<Read> {
    let rank = skill.attribute.as_deref().map_or(0, &rank_of);
    let nothing = gw_sim::Effect::Nothing;
    // Some of those that nobody uses are not in the numbers of the game, and theirs would not count
    let is_unused = [FORM, "effect", "flux effect"].contains(&skill.skill_type.as_str());
    let unused = || is_unused.then(|| SimSkill::new(id, nothing));
    let real = SimSkill::real(SkillId(id), rank, nothing).or_else(unused)?;
    let kind = kind_of(&skill.skill_type);
    // Read off skills whose target is known: 0 is oneself, 3 an ally, 4 another ally, 5 and 16 a foe
    let aim = match skills::numbers(SkillId(id)).map_or(0, |it| it.target) {
        _ if creature_skills::aim_of(&skill.name).is_some() => {
            creature_skills::aim_of(&skill.name)?
        }
        _ if NEED_A_FOE.contains(&skill.name.as_str()) => Aim::Foe,
        _ if FOR_AN_ALLY.contains(&skill.name.as_str()) => Aim::Ally,
        // The pet has the target of its master
        _ if kind == SkillKind::PetAttack || pets::is_for_pet(skill) => Aim::Own,
        _ if skill.name == REVIVES_PETS => Aim::Own,
        _ if revives_at_once(skill) => Aim::DeadAlly,
        _ if skill.name == TOUCHES_SPIRIT => Aim::Spirit,
        4 => Aim::OtherAlly,
        3 if says(skill, "not usable on yourself") => Aim::OtherAlly,
        3 => Aim::Ally,
        5 | 16 => Aim::Foe,
        _ if kind == SkillKind::Attack => Aim::Foe,
        _ => Aim::Own,
    };
    let mut reader = Reader {
        skill,
        rank_of: &rank_of,
        rank,
        death_magic: rank_of(DEATH_MAGIC),
        half_level: rank_of(HALF_THE_LEVEL),
        // https://wiki.guildwars.com/wiki/Primary_attribute: 3.2 for each rank, rounded down
        favor: rank_of(DIVINE_FAVOR) * 16 / 5,
        longer: match kind {
            SkillKind::Weapon => longer_weapons(rank_of(SPAWNING_POWER)),
            _ => 0,
        },
        aim,
        deeds: Vec::new(),
        stays: Vec::new(),
        kind,
        spirit: None,
        trap: Vec::new(),
        zones: Vec::new(),
        ends: None,
        last_damage: 0,
        missing: Vec::new(),
    };
    let is_alone = reader.alone().is_some();
    for effect in skill.does.iter().filter(|_| !is_alone) {
        let is_done = reader.of_compared(effect).is_some()
            || reader.of_weapon_fighters(effect).is_some()
            || reader.of_healers(effect).is_some()
            || reader.pays_back(effect).is_some()
            || reader.changed(effect).is_some()
            || reader.effect(effect).is_some()
            || reader.more(effect).is_some();
        if !is_done {
            reader.missing.push(describe(effect));
        }
    }
    let favor = reader.favor;
    let is_in_one = IN_ONE.contains(&skill.name.as_str());
    let gives_health = GIVES_HEALTH.contains(&skill.name.as_str());
    let mut exposes = skill.does.iter().filter(|effect| is_while_used(effect));
    let exposed = exposes.find_map(|effect| Some(reader.number(&effect.amount)? as i32));
    let pays_for_corpse = |it: &&Effect| it.only_if.as_deref() == Some("no corpse exploited");
    let without_corpse = skill.does.iter().find(pays_for_corpse);
    let without_corpse = without_corpse.and_then(|it| reader.points(it));
    let (mut deeds, missing) = reader.end();
    if is_in_one {
        let is_it = |deed: &&mut Deed| matches!(deed.what, Does::Damage(..) | Does::Heal(_));
        for deed in deeds.iter_mut().filter(is_it).skip(1) {
            deed.joins = true;
        }
    }
    if gives_health {
        deeds = deeds.into_iter().map(Deed::without_healing).collect();
    }
    let mut heals_aside = false;
    let is_of_monk = skill.list == "monk";
    // Those without a target heal whoever uses them, see https://wiki.guildwars.com/wiki/Healing_Ring
    let gets_favor = match aim {
        Aim::Ally | Aim::OtherAlly => Some(To::Target),
        Aim::Own => Some(To::Own),
        _ => None,
    };
    if let Some(to) = gets_favor.filter(|_| is_of_monk && kind.is_spell() && favor > 0) {
        let times = if skill.does.iter().any(doubles_favor) {
            2
        } else {
            1
        };
        heals_aside = !deeds.iter().any(|it| matches!(it.what, Does::Heal(_)));
        deeds.push(Deed::new(Does::Heal(favor * times), to));
    }
    if kind == SkillKind::Attack {
        strikes_others(skill, &mut deeds);
    }
    let is_harder = |deed: &Deed| matches!(deed.what, Does::StrikeHarder(_));
    if kind == SkillKind::Attack && !deeds.iter().any(is_harder) {
        // At least it is an attack
        deeds.push(Deed::new(Does::StrikeHarder(0), To::Target));
    }
    // A touch, or as far as spells go
    let range = match kind {
        SkillKind::Attack => reach,
        _ if skill.skill_type.contains("touch") => range::exact::TOUCH,
        _ => range::exact::SPELL,
    };
    let has_half = skill.skill_type.contains("half range")
        || weapon_fighters::HALF_RANGE.contains(&skill.name.as_str())
        || skill.does.iter().any(|it| {
            let text = it.text.as_deref();
            text.is_some_and(|text| HALF_RANGE.contains(&text))
        });
    let range = if has_half { range / 2.0 } else { range };
    let mut skill_of_game = real.range(range).does(kind, aim, deeds);
    let is_faster =
        |it: &&Effect| it.what == "faster_casting" && it.only_if.as_deref() == Some(UNENCHANTED);
    if let Some(Amount::Number(percent)) = skill
        .does
        .iter()
        .find(is_faster)
        .and_then(|it| it.amount.clone())
    {
        skill_of_game = skill_of_game.faster_while(While::NotEnchanted, percent as u32);
    }
    if let Some(percent) = without_corpse {
        skill_of_game = skill_of_game.without_corpse(percent);
    }
    if kind == SkillKind::Well {
        skill_of_game = skill_of_game.without_corpse(caster_skills::WELL_WITHOUT_CORPSE);
    }
    let takes_corpse = |effect: &Effect| {
        let text = effect.text.as_deref();
        text.is_some_and(|text| text.starts_with("exploit") && text.contains("corpse"))
    };
    // Those who raise something look for one themselves
    if skill.does.iter().any(takes_corpse) && !has(skill, "summon") {
        skill_of_game = skill_of_game.needs_corpse();
    }
    let spares = |it: &Effect| {
        it.text.as_deref() == Some("you do not sacrifice health")
            || it.only_if.as_deref() == Some("no spirit within earshot")
    };
    if skill.does.iter().any(spares) {
        skill_of_game = skill_of_game.spared_by_spirit();
    }
    if heals_aside {
        skill_of_game = skill_of_game.heals_aside();
    }
    if let Some(armor) = exposed {
        skill_of_game = skill_of_game.exposes(armor);
    }
    skill_of_game = single_skills::limits(&skill.name, skill_of_game);
    skill_of_game = boss_skills::limits(&skill.name, skill_of_game);
    if skill.name == creature_skills::DEVOURER_SIEGE {
        skill_of_game = skill_of_game.not_nearer(range::exact::NEARBY).flies();
    }
    if skill.ids.contains(&creature_skills::TURTLES_OF_THE_GROVE) {
        skill_of_game = skill_of_game
            .range(creature_skills::REACH_OF_TURTLES)
            .stopped_by_each(creature_skills::STOPS_TURTLES)
            .flies();
    }
    if skill.ids.contains(&creature_skills::TURTLES_OF_GYALA) {
        // "Can be activated from approximately spirit range", which was this far for the others.
        // https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(Gyala_Hatchery)
        let reach = creature_skills::REACH_OF_TURTLES;
        skill_of_game = skill_of_game.range(reach).at_smoke();
    }
    if MISS_WHO_STANDS.contains(&skill.name.as_str()) {
        skill_of_game = skill_of_game.needs_knock_down();
    }
    if skill.needs.iter().any(|it| it == "enchantment") {
        skill_of_game = skill_of_game.needs(While::Enchanted(1));
    }
    if PROJECTILES.contains(&skill.name.as_str()) {
        skill_of_game = skill_of_game.flies();
    }
    if FOR_PLACE.contains(&skill.name.as_str()) {
        skill_of_game = skill_of_game.for_place();
    }
    let mut texts = skill.does.iter().filter_map(|it| it.text.as_deref());
    if texts.any(|text| EASY_TO_INTERRUPT.contains(&text)) {
        skill_of_game = skill_of_game.is_easy_to_interrupt();
    }
    if SPECIAL_ARMOR.contains(&skill.name.as_str()) {
        skill_of_game = skill_of_game.with_special_armor();
    }
    let skill = skill_of_game.flight(weapons::flight(skill));
    Some(Read { skill, missing })
}

/// Whether it makes attacks faster and nothing else that is of use, such as Frenzy and Flail.
// https://wiki.guildwars.com/wiki/Hard_mode: foes "will not activate skills that increase attack speed with no other benefit"
fn only_speeds_attacks(skill: &Skill) -> bool {
    let is_no_use = |it: &Effect| match it.what.as_str() {
        "damage_taken_percent" | "slower_move" | "disable" | "cost" | "ends" => true,
        "damage_percent" => matches!(it.amount, Some(Amount::Number(percent)) if percent < 0.0),
        // Not that of a pet or of others
        "faster_attack" => matches!(it.to.as_deref(), None | Some("self")),
        _ => false,
    };
    has(skill, "faster_attack") && skill.does.iter().all(is_no_use)
}

/// It can be used only once before the next morale boost, which foes never get.
// https://wiki.guildwars.com/wiki/Resurrection_Signet
pub fn needs_morale(skill: &Skill) -> bool {
    let mut texts = skill.does.iter().filter_map(|it| it.text.as_deref());
    texts.any(|text| text.starts_with("recharges only") && text.ends_with("a morale boost"))
}

/// Foes do not use it: it is always there, such as Turtle Shell, or those in hard mode have no use for it.
// Recorded: one Frenzy of The Afflicted Maaka in normal mode, and none of more than 300 foes in hard mode who have it
pub fn is_not_used_by_foes(skill: &Skill, is_hard: bool) -> bool {
    let numbers = [
        skill.energy,
        skill.adrenaline,
        skill.activation,
        skill.recharge,
    ];
    let is_always_there = numbers.iter().all(Option::is_none)
        && matches!(
            kind_of(&skill.skill_type),
            SkillKind::Other | SkillKind::Stance
        );
    is_always_there || is_hard && only_speeds_attacks(skill)
}

fn says(skill: &Skill, only_if: &str) -> bool {
    let mut does = skill.does.iter();
    does.any(|effect| effect.only_if.as_deref() == Some(only_if))
}

pub fn has(skill: &Skill, what: &str) -> bool {
    skill.does.iter().any(|effect| effect.what == what)
}

/// And not only when something ends or somebody dies.
fn revives_at_once(skill: &Skill) -> bool {
    let mut does = skill.does.iter();
    does.any(|effect| effect.what == "resurrect" && effect.on.is_none())
}

pub fn kind_of(skill_type: &str) -> SkillKind {
    let is = |word| skill_type.contains(word);
    match () {
        () if is("trap") => SkillKind::Trap,
        () if is("well spell") => SkillKind::Well,
        () if is("ward spell") => SkillKind::Ward,
        () if is("hex") => SkillKind::Hex,
        () if is("enchantment") => SkillKind::Enchantment,
        () if is("weapon spell") => SkillKind::Weapon,
        () if is("item spell") => SkillKind::Item,
        () if is("spell") => SkillKind::Spell,
        () if is("signet") => SkillKind::Signet,
        () if is("ritual") => SkillKind::Ritual,
        () if is("pet attack") => SkillKind::PetAttack,
        () if is("attack") => SkillKind::Attack,
        () if is("stance") => SkillKind::Stance,
        () if is("preparation") => SkillKind::Preparation,
        () if is("glyph") => SkillKind::Glyph,
        () if is("shout") || is("chant") => SkillKind::Shout,
        () if is("echo") => SkillKind::Echo,
        () => SkillKind::Other,
    }
}

fn describe(effect: &Effect) -> String {
    let parts = [
        Some(effect.what.as_str()),
        effect.of.as_deref(),
        effect.on.as_deref(),
        effect.only_if.as_deref(),
        effect.text.as_deref(),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

pub struct Reader<'a> {
    pub skill: &'a Skill,
    pub rank_of: &'a dyn Fn(&str) -> u32,
    pub rank: u32,
    pub death_magic: u32,
    pub half_level: u32,
    /// What Divine Favor adds to the healing of a spell of a monk.
    pub favor: u32,
    /// How many percent longer than usual everything stays.
    pub longer: u32,
    pub aim: Aim,
    pub deeds: Vec<Deed>,
    /// Everything that stays on the same ones is one thing.
    pub stays: Vec<(To, Stay)>,
    pub kind: SkillKind,
    pub spirit: Option<Spirit>,
    /// What a trap does to those around it.
    pub trap: Vec<Deed>,
    /// What stays on those in a well or ward.
    pub zones: Vec<(ZoneFor, Stay)>,
    /// What ends everything that stays, and after how often.
    pub ends: Option<(u32, When)>,
    pub last_damage: u32,
    pub missing: Vec<String>,
}

impl Reader<'_> {
    pub fn number(&self, amount: &Option<Amount>) -> Option<f32> {
        let amount = amount.as_ref()?;
        let other = match amount {
            Amount::Value(name) => self.skill.values_by.get(name),
            Amount::Number(_) => None,
        };
        let rank = other.map_or(self.rank, |attribute| (self.rank_of)(attribute));
        self.skill.at_rank(amount, rank)
    }

    /// How long the skill itself says that everything stays, for effects that do not say it.
    fn time_until_end(&self) -> Duration {
        let ends = self.skill.does.iter().filter(|it| it.what == "ends");
        ends.filter_map(|it| self.lasts(it))
            .next()
            .unwrap_or(UNTIL_REMOVED)
    }

    pub fn points(&self, effect: &Effect) -> Option<u32> {
        Some(self.number(&effect.amount)?.abs().round() as u32)
    }

    pub fn lasts(&self, effect: &Effect) -> Option<Duration> {
        let seconds = self.number(&effect.lasts)?;
        Duration::try_from_secs_f32(seconds).ok()
    }

    /// Whether the target gets the same by another effect of the skill, so that this one is only for those around it.
    fn is_beside_target(&self, effect: &Effect) -> bool {
        self.skill.does.iter().any(|other| {
            let is_for_target = other.to.is_none() && other.area.is_none();
            let is_same = other.what == effect.what && other.of == effect.of;
            let is_always = other.only_if.is_none() && other.against.is_empty();
            // Those of one kind get something else, and the target may be one of them
            let is_always = is_always && effect.against.is_empty();
            let is_same_case = other.only_if == effect.only_if && other.against == effect.against;
            is_for_target && is_same && (is_always || is_same_case) && other.on == effect.on
        })
    }

    /// Whom an effect is for.
    pub fn to(&self, effect: &Effect) -> Option<To> {
        let is_nearest = effect.only_if.as_deref() == Some("the spirit nearest you");
        let area = match effect.area.as_deref() {
            None => None,
            Some("adjacent") => Some(range::exact::ADJACENT),
            Some("nearby") if NEARBY_IS_LESS.contains(&self.skill.name.as_str()) => {
                Some(range::exact::NEARBY_OF_SOME)
            }
            Some("nearby") => Some(range::exact::NEARBY),
            Some("in the area") => Some(range::exact::AREA),
            Some("earshot") => Some(range::exact::EARSHOT),
            Some("spirit range") => Some(range::exact::SPIRIT),
            Some(_) => return None,
        };
        let around = |range| To::FoesAround {
            range,
            // What the others get stands beside what the target gets
            with_target: !self.is_beside_target(effect)
                && !effect.only_if.as_deref().is_some_and(|text| {
                    text.starts_with("main foe") || text.ends_with("the target takes")
                }),
            most: self.number(&effect.targets).map(|count| count as usize),
        };
        Some(match (effect.to.as_deref(), area) {
            (Some("self"), _) => To::Own,
            (Some("party"), Some(range)) if effect.around.as_deref() == Some("target") => {
                To::PartyOfTarget(range)
            }
            // Minions are allies, but not in the party
            (Some("party"), Some(range)) if effect.around.is_none() => To::Party(range),
            (Some("allies"), Some(range)) if effect.on.as_deref() == Some(CREATION) => {
                To::AlliesAround(range)
            }
            (Some("allies"), None) if effect.on.as_deref() == Some(ALLY_HITS) => To::Target,
            (Some("spirits"), _) if is_nearest => To::NearestSpirit,
            (Some("spirits"), area) => To::Spirits(area.unwrap_or(range::exact::PARTY)),
            (Some("foes"), Some(range)) => around(range),
            (Some("attacker" | "other"), None) => To::Target,
            (None, Some(range)) if self.aim == Aim::Foe => around(range),
            (None, None) => To::Target,
            _ => return None,
        })
    }

    fn only_if(&self, effect: &Effect) -> Option<OnlyIf> {
        let Some(text) = effect.only_if.as_deref() else {
            return Some(OnlyIf::Always);
        };
        Some(match text {
            "a spell or chant was interrupted" | "the action was a spell" => {
                OnlyIf::InterruptedSpell
            }
            "main foe was using a skill" => OnlyIf::UsedSkill,
            "an enchantment was removed" | "a hex was removed from the ally" => OnlyIf::Removed,
            "main foe has a hex or enchantment" => OnlyIf::HexOrEnchantment,
            "2 or more hexes on the foe" => OnlyIf::Hexes(2),
            "you are below the health threshold" => {
                let part = self.number(&Some(Amount::Value("% Health".into())))?;
                OnlyIf::HealthBelow(part as u32)
            }
            "you are Overcast" => OnlyIf::Overcast,
            "you have more Energy than the foe" => OnlyIf::MoreEnergy,
            "within earshot of a spirit" => OnlyIf::SpiritNear,
            // Those who choose the skill see to it, or it is so in every fight
            _ if effect.what == "resurrect" => OnlyIf::Always,
            "spell or chant"
            | "a spell or chant"
            | "the spirit nearest you"
            | "5 per health the spirit lost"
            | "7 for each point of Energy lost"
            | "75% of the damage the target takes"
            | "percent of max health per attack"
            | "projectile"
            | "arrows"
            | "allies near the creature"
            | STANDING
            | "wielding daggers"
            | "attacking in melee"
            | "follows a lead attack"
            | "follows an off-hand attack"
            | "foe hit by the target ally"
            | "equals Divine Favor bonus"
            | "Binding Rituals, minimum cost 5" => OnlyIf::Always,
            // Such as "non-spirits" and "the spirit itself": the spirits here are like that
            _ if text.contains("spirit") && self.spirit.is_some() => OnlyIf::Always,
            _ => return None,
        })
    }

    /// A minion out of a corpse, or one that takes the place of another when that one dies.
    fn raises(&mut self, effect: &Effect, kind: minions::Kind) -> Option<()> {
        let level = self.number(&effect.level)? as u32;
        let count = self.number(&effect.times).map_or(1, |it| it as usize);
        let minion = minions::minion(kind, level, self.death_magic).count(count);
        match effect.on.as_deref() {
            // It needs no corpse: https://wiki.guildwars.com/wiki/Star_Servant
            None if kind == minions::Kind::CelestialHorror => {
                self.deeds.push(Deed::new(Does::Spawn(minion), To::Own));
                Some(())
            }
            None => {
                self.deeds.push(Deed::new(Does::Raise(minion), To::Own));
                Some(())
            }
            // https://wiki.guildwars.com/wiki/Malign_Intervention
            Some("death") => {
                let deed = Deed::new(Does::Spawn(minion.free()), To::Holder);
                self.does_when(To::Target, self.lasts(effect)?, When::Dies, deed);
                Some(())
            }
            Some("shambling horror dies") => {
                let last = self.deeds.last_mut()?;
                let Does::Raise(first) = &mut last.what else {
                    return None;
                };
                let deed = Deed::new(Does::Spawn(minion), To::Holder);
                *first = first
                    .clone()
                    .stays(Stay::new(UNTIL_REMOVED).on(When::Dies, deed));
                Some(())
            }
            Some(_) => None,
        }
    }

    /// `None` if it cannot be simulated.
    pub fn effect(&mut self, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        if what == "summon"
            && let Some(kind) = effect.of.as_deref().and_then(minions::by_name)
        {
            return self.raises(effect, kind);
        }
        // They come with everything that they can do, see there
        if what == "summon" && summons::ally_of_skill(&self.skill.name).is_some() {
            return Some(());
        }
        let raises = |deed: &Deed| matches!(deed.what, Does::Raise(_));
        // The minion brings that itself
        if effect.on.as_deref() == Some("celestial horror hits with attack") {
            return Some(());
        }
        if effect.text.as_deref() == Some("exploits a fresh corpse") {
            return self.deeds.iter().any(raises).then_some(());
        }
        if what == "heal" && effect.to.as_deref() == Some("minions") {
            let points = self.points(effect)?;
            self.deeds
                .push(Deed::new(Does::HealMinions(points), To::Own));
            return Some(());
        }
        if what == "summon" {
            let mut spirit = Spirit::new(
                self.number(&effect.level)? as u32,
                self.lasts(effect).unwrap_or(UNTIL_REMOVED),
            );
            if let Some(count) = self.number(&effect.times) {
                spirit = spirit.count(count as u32);
            }
            let ids = self.skill.ids.iter().map(|id| SkillId(*id));
            if let Some(kinds) = ids.into_iter().find_map(gw_data::spirits::kinds_of) {
                spirit = spirit.kinds(kinds.iter().map(|kind| kind.0));
            }
            self.spirit = Some(spirit);
            return Some(());
        }
        let is_of_spirit = matches!(
            effect.on.as_deref(),
            Some("spirit attack" | "spirit's attack")
        );
        if self.spirit.is_some()
            && (is_of_spirit
                || effect.area.as_deref() == Some("spirit range")
                || what == "health_loss")
        {
            return self.of_spirit(effect);
        }
        let only_if = self.only_if(effect)?;
        match what {
            "ends" => return self.ends(effect),
            "fail" if effect.on.as_deref() == Some("next spell on your ally") => {
                let stay = self.stay(To::Target, self.lasts(effect)?);
                *stay = stay.clone().gives(Gives::SpellFails);
                return Some(());
            }
            // The effect before it has put the hex on all of them
            "other"
                if matches!(
                    effect.text.as_deref(),
                    Some("foes near the target are hexed too" | COVERS_ADJACENT)
                ) =>
            {
                return (!self.stays.is_empty()).then_some(());
            }
            "cheaper_skills" => {
                let stay = self.stay(To::Own, self.lasts(effect)?);
                *stay = stay.clone().gives(Gives::EasyRituals);
                return Some(());
            }
            "recharge_skills" if effect.of.as_deref() == Some("Binding Rituals as used") => {
                let (lasts, times) = (self.lasts(effect)?, self.number(&effect.times)?);
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().times(times as u32);
                return Some(());
            }
            _ => {}
        }
        if let Some(gives) = self.gives(effect)
            && let Some(lasts) = self.lasts(effect)
            && effect.on.is_none()
        {
            let armor_of_some =
                what == "armor" && effect.only_if.as_deref().is_some_and(|it| it != STANDING);
            if !effect.against.is_empty() || only_if != OnlyIf::Always || armor_of_some {
                return None;
            }
            let stay = self.stay(self.to(effect)?, lasts);
            *stay = stay.clone().gives(gives);
            return Some(());
        }
        if what == "damage_percent" && effect.against == ["enchanted"] {
            return self.other_damage_if_enchanted(self.number(&effect.amount)?);
        }
        let against: Option<Vec<_>> = effect.against.iter().map(|it| against(it)).collect();
        let against = against?;
        let can_be_against = matches!(effect.on.as_deref(), None | Some("hit" | "each second"));
        if !against.is_empty() && !can_be_against {
            return None;
        }
        let does = self.does(effect)?;
        let to = match (effect.on.as_deref(), effect.to.as_deref()) {
            // Wherever they are. The dead among them have to be near
            (Some("drop"), Some("party")) if !matches!(does, Does::Revive { .. }) => {
                To::Party(range::exact::PARTY)
            }
            _ => self.to(effect)?,
        };
        match effect.on.as_deref() {
            None | Some("hit") => {
                let deed = Deed::new(does, to).only_if(only_if);
                self.deeds.push(deed.against(against));
            }
            Some("attack") => self.when(effect, To::Target, When::Attacks, does, To::Target)?,
            Some("that spell failing") => {
                // The one with the hex gets its own damage
                let to = match to {
                    To::FoesAround { range, most, .. } => To::FoesAround {
                        range,
                        most,
                        with_target: false,
                    },
                    to => to,
                };
                self.when(effect, To::Target, When::SpellFailed, does, to)?;
            }
            // Around whoever used it, and it is not on others alone
            Some("a hexed foe successfully uses a skill") => {
                self.when(effect, to, When::UsesSkill, does, to)?;
            }
            Some("struck by a spirit's attack") => {
                self.when(effect, to, When::StruckBySpirit, does, To::Target)?;
            }
            Some("ally struck by an attack") => {
                self.when_on(
                    To::Target,
                    When::Struck,
                    does,
                    To::Target,
                    self.time_until_end(),
                );
            }
            Some("each hit") => {
                let times = self.number(&effect.times);
                let lasts = self
                    .stays_for(effect)
                    .unwrap_or_else(|| self.time_until_end());
                // Nobody gives something good to the one that was hit
                let is_good = matches!(
                    does,
                    Does::GainEnergy(_) | Does::Heal(_) | Does::GainAdrenaline(_)
                );
                let to = if is_good { To::Holder } else { To::Target };
                self.when_on(To::Target, When::Hits, does, to, lasts);
                if let Some(times) = times {
                    let stay = self.stay(To::Target, lasts);
                    *stay = stay.clone().counted(times as u32, When::Hits);
                }
            }
            // Whoever hits one with the hex gets it
            Some(ALLY_HITS) => {
                let around = To::FoesAround {
                    range: range::exact::ADJACENT,
                    with_target: true,
                    most: None,
                };
                let covers = |it: &Effect| it.text.as_deref() == Some(COVERS_ADJACENT);
                let on = match self.skill.does.iter().any(covers) {
                    true => around,
                    false => To::Target,
                };
                self.when(effect, on, When::Struck, does, To::Target)?;
            }
            Some(CREATION) => self.when(effect, To::Own, When::Creates, does, to)?,
            Some("drop") => {
                let to = match (&does, to) {
                    (Does::Revive { .. }, To::Party(range)) => To::Dead(range),
                    _ => to,
                };
                self.when(effect, To::Own, When::Dropped, does, to)?;
            }
            Some("end") => self.when(effect, To::Target, When::Ends, does, to)?,
            Some("each second") => {
                let deed = Deed::new(does, to).only_if(only_if).against(against);
                self.does_each(effect, 1, self.lasts(effect)?, deed);
            }
            Some(text) => {
                let seconds = text.strip_prefix("after ")?.strip_suffix(" seconds")?;
                let after = Duration::from_secs(seconds.parse().ok()?);
                let deed = Deed::new(does, to).only_if(only_if);
                self.deeds
                    .push(Deed::new(Does::Later(after, vec![deed]), To::Target));
            }
        }
        Some(())
    }

    /// The damage before it is so many percent more, or less, for the enchanted.
    fn other_damage_if_enchanted(&mut self, percent: f32) -> Option<()> {
        let deed = self.deeds.last_mut()?;
        let Does::Damage(points, kind) = deed.what else {
            return None;
        };
        deed.only_if = OnlyIf::NotEnchanted;
        let points = (points as f32 * (1.0 + percent / 100.0)).round() as u32;
        let deed = Deed::new(Does::Damage(points, kind), deed.to).only_if(OnlyIf::Enchanted);
        self.deeds.push(deed);
        Some(())
    }

    /// Something happens each time as long as this stays on `on`.
    fn when(&mut self, effect: &Effect, on: To, when: When, does: Does, to: To) -> Option<()> {
        let own = self.lasts(effect);
        let known = self.stays.iter().find(|(it, _)| *it == on);
        let lasts = own.or(known.map(|(_, stay)| stay.lasts()))?;
        self.when_on(on, when, does, to, lasts);
        Some(())
    }

    fn when_on(&mut self, on: To, when: When, does: Does, to: To, lasts: Duration) {
        // The damage of a hit is counted before it has hit
        if let (When::Hits, Does::StrikeHarder(points)) = (when, &does) {
            let gives = Gives::StrikeHarder(*points as i32);
            let stay = self.stay(on, lasts);
            *stay = stay.clone().gives(gives);
            return;
        }
        let stay = self.stay(on, lasts);
        *stay = stay.clone().on(when, Deed::new(does, to));
    }

    pub fn stay(&mut self, to: To, lasts: Duration) -> &mut Stay {
        let place = match self.stays.iter().position(|(it, _)| *it == to) {
            Some(place) => place,
            None => {
                self.stays.push((to, Stay::new(lasts)));
                self.stays.len() - 1
            }
        };
        &mut self.stays[place].1
    }

    fn ends(&mut self, effect: &Effect) -> Option<()> {
        // Without a time it only says again how often it works
        if let Some(lasts) = self.lasts(effect) {
            for (_, stay) in &mut self.stays {
                *stay = stay.clone().lasting(lasts);
            }
        }
        Some(())
    }

    /// What it changes as long as it stays.
    pub fn gives(&self, effect: &Effect) -> Option<Gives> {
        let number = self.number(&effect.amount)?;
        let number = if effect.less { -number.abs() } else { number };
        let percent = number.abs() as u32;
        Some(match effect.what.as_str() {
            "health_regeneration" => Gives::HealthPips(number),
            "slower_move" => Gives::SlowerMove(percent),
            "slower_attack" => Gives::SlowerAttack(percent),
            "armor" if effect.only_if.as_deref() == Some(STANDING) => {
                Gives::ArmorStanding(number as i32)
            }
            "armor" => Gives::Armor(number as i32),
            "block" => Gives::Block(percent),
            "less_damage_taken_percent" => Gives::LessDamage(percent),
            "more_attack_damage" => Gives::StrikeHarder(number as i32),
            "double_strike" => Gives::StrikeTwice(percent),
            "faster_arrows" => Gives::ArrowsFaster(percent),
            _ => return None,
        })
    }

    pub fn does(&mut self, effect: &Effect) -> Option<Does> {
        Some(match effect.what.as_str() {
            "damage" => {
                let points = match effect.only_if.as_deref() {
                    Some("75% of the damage the target takes") => {
                        (self.last_damage as f32 * PART_FOR_OTHERS).round() as u32
                    }
                    _ => self.points(effect)?,
                };
                self.last_damage = points;
                // https://wiki.guildwars.com/wiki/Shadow_damage: it ignores armor
                let kind = effect.damage.as_deref().filter(|it| *it != "shadow");
                // Holy damage of skills does so too, and still counts twice against minions
                let kind = kind.filter(|it| !effect.ignores_armor || *it == "holy");
                Does::Damage(points, kind.map(damage_kind))
            }
            "life_stealing" => Does::StealHealth(self.points(effect)?),
            "health_loss" => Does::LoseHealth(self.points(effect)?),
            "heal" if effect.only_if.as_deref() == Some("equals Divine Favor bonus") => {
                Does::Heal(self.favor)
            }
            // Spirits cannot be healed, but this reaches them: https://wiki.guildwars.com/wiki/Heal
            "heal"
                if effect.to.as_deref() == Some("spirits")
                    || effect.on.as_deref() == Some(CREATION) =>
            {
                Does::GainHealth(self.points(effect)?)
            }
            "heal" => Does::Heal(self.points(effect)?),
            "energy_gain" => {
                // This is the gain from a spirit with all its energy, and beside it stands the part that it is
                let mut effects = self.skill.does.iter();
                match effects.find(|it| it.text.as_deref() == Some(DRAINS_SPIRIT)) {
                    Some(part) => Does::DrainSpirit(self.points(part)?),
                    None => Does::GainEnergy(self.points(effect)?),
                }
            }
            "energy_loss" => Does::LoseEnergy(self.points(effect)?),
            "more_attack_damage" => Does::StrikeHarder(self.points(effect)?),
            "interrupt" => Does::Interrupt {
                // "Interrupts spell-casting" and "interrupts foes attempting to cast spells"
                only_spells: matches!(self.skill.name.as_str(), "Maelstrom" | "Choking Gas")
                    || matches!(
                        effect.only_if.as_deref(),
                        Some("spell or chant" | "a spell or chant")
                    ),
            },
            "remove_hex" | "remove_enchantment" => {
                let is_hex = effect.what == "remove_hex";
                let count = self.points(effect);
                match count.or(self.number(&effect.times).map(|it| it as u32)) {
                    None | Some(1) if is_hex => Does::RemoveHex,
                    None | Some(1) => Does::RemoveEnchantment,
                    Some(count) if is_hex => Does::RemoveKind(SkillKind::Hex, count),
                    Some(count) => Does::RemoveKind(SkillKind::Enchantment, count),
                }
            }
            "remove_condition" => {
                let count = self
                    .points(effect)
                    .or(self.number(&effect.times).map(|it| it as u32));
                let only = effect.of.as_deref().map(condition);
                match (count, only) {
                    (count, Some(Some(only))) => {
                        Does::RemoveCondition(count.unwrap_or(1), Some(only))
                    }
                    (Some(count), None) => Does::RemoveCondition(count, None),
                    // All, or several kinds of them
                    _ => Does::RemoveConditions,
                }
            }
            "condition" => {
                let condition = condition(effect.of.as_deref()?)?;
                Does::Leaves(Stay::condition(condition, self.lasts(effect)?))
            }
            "resurrect" => {
                let energy = self.number(&Some(Amount::Value("% Energy".into())));
                let energy = energy.unwrap_or(0.0) as u32;
                let health = self.number(&effect.amount).map(|percent| percent as u32);
                Does::Revive { health, energy }
            }
            "other"
                if effect
                    .text
                    .as_deref()?
                    .contains("shadow step to your location") =>
            {
                Does::CallSpirits
            }
            _ => return None,
        })
    }

    /// What the spirit of this skill does.
    fn of_spirit(&mut self, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let does = self.does(effect);
        let spirit = self.spirit.clone()?;
        let percent = points.unwrap_or(0);
        self.spirit = Some(match effect.what.as_str() {
            "heal" => spirit.heals_master(points?),
            "damage" | "life_stealing" => spirit.attacks(does?),
            "damage_limit" => spirit.guards(Guard::Limit { percent, costs: 0 }),
            "less_damage_taken" => spirit.guards(Guard::Less(points?)),
            "block" => spirit.guards(Guard::Block { percent, costs: 0 }),
            // It pays for what it has just done
            "health_loss" => spirit.pays(points?),
            _ => return None,
        });
        Some(())
    }

    fn end(mut self) -> (Vec<Deed>, Vec<String>) {
        self.end_more();
        if let Some(mut spirit) = self.spirit.take() {
            // Such as Wanderlust: its attacks have only a number, and no effect of their own
            let damage = self.number(&Some(Amount::Value("Damage".into())));
            if let Some(damage) = damage.filter(|_| !spirit.does_something()) {
                spirit = spirit.attacks(Does::Damage(damage as u32, None));
            }
            self.deeds.push(Deed::new(Does::Summon(spirit), To::Own));
        }
        for (to, stay) in self.stays {
            let stay = stay.longer(self.longer);
            self.deeds.push(Deed::new(Does::Leaves(stay), to));
        }
        // A skill for oneself is used on oneself, whoever is the target at that moment
        if self.aim == Aim::Own {
            for deed in &mut self.deeds {
                let is_at_place = matches!(deed.what, Does::Later(..) | Does::Place(_));
                if deed.to == To::Target && !is_at_place {
                    deed.to = To::Own;
                }
            }
        }
        (self.deeds, self.missing)
    }
}

/// `None` for what is not simulated.
pub fn against(name: &str) -> Option<Against> {
    Some(match name {
        "casting" | "using a skill" => Against::Casting,
        "attacking" => Against::Attacking,
        "moving" => Against::Moving,
        "near one of your allies" => Against::NearEnemy(range::exact::NEARBY),
        "not near an ally" => Against::Alone(range::exact::NEARBY),
        "not adjacent to any of its allies" => Against::Alone(range::exact::ADJACENT),
        "not moving" => Against::Standing,
        "knocked down" => Against::KnockedDown,
        "charr" => Against::Creature("Charr"),
        "demon" => Against::Creature("Demon"),
        "destroyer" => Against::Creature("Destroyer"),
        "undead" => Against::Creature("Undead"),
        "skeleton" => Against::Creature("Skeleton"),
        "hexed" => Against::Hexed,
        "enchanted" => Against::Enchanted,
        "any condition" => Against::AnyCondition,
        "summoned" => Against::Summoned,
        "within earshot" => Against::Within(range::exact::EARSHOT),
        "below 50% health" => Against::HealthBelow(50),
        "above 50% health" => Against::HealthAbove(50),
        "below 90% health" => Against::HealthBelow(90),
        "not using a skill" => Against::NotUsingSkill,
        "above 90% health" => Against::HealthAbove(90),
        "more health than you" => Against::MoreHealth,
        "less health than you" => Against::LessHealth,
        "weakness" => Against::Condition(Condition::Weakness),
        "bleeding" => Against::Condition(Condition::Bleeding),
        "blind" => Against::Condition(Condition::Blind),
        "burning" => Against::Condition(Condition::Burning),
        "cracked armor" => Against::Condition(Condition::CrackedArmor),
        "crippled" => Against::Condition(Condition::Crippled),
        "deep wound" => Against::Condition(Condition::DeepWound),
        "poisoned" => Against::Condition(Condition::Poison),
        _ => return None,
    })
}

pub fn damage_kind(name: &str) -> DamageKind {
    match name {
        "cold" => DamageKind::Cold,
        "earth" => DamageKind::Earth,
        "fire" => DamageKind::Fire,
        "holy" => DamageKind::Holy,
        "lightning" => DamageKind::Lightning,
        "blunt" => DamageKind::Blunt,
        "piercing" => DamageKind::Piercing,
        "slashing" => DamageKind::Slashing,
        _ => DamageKind::Other,
    }
}

/// More damage to foes around somebody means that the attack hits all of them, as with Cyclone Axe and Barrage. Triple Chop names its
/// target and those around apart, with the same number.
fn strikes_others(skill: &Skill, deeds: &mut Vec<Deed>) {
    let is_around_self =
        |it: &Effect| it.what == "more_attack_damage" && it.around.as_deref() == Some("self");
    let is_around_self = skill.does.iter().any(is_around_self);
    let found = deeds.iter().position(|it| {
        matches!(
            (&it.what, it.to),
            (Does::StrikeHarder(_), To::FoesAround { .. })
        )
    });
    let Some(found) = found else {
        return;
    };
    let To::FoesAround {
        range,
        with_target,
        most,
    } = deeds[found].to
    else {
        return;
    };
    let has_target = deeds
        .iter()
        .any(|it| matches!((&it.what, it.to), (Does::StrikeHarder(_), To::Target)));
    if has_target {
        deeds.remove(found);
    } else {
        deeds[found].to = To::Target;
    }
    let others = if is_around_self {
        Does::StrikeAll(range)
    } else {
        // The number in the database counts the target too
        let most = most.map_or(usize::MAX, |most| {
            most - usize::from(with_target && most > 0)
        });
        Does::StrikeMore { most, range }
    };
    deeds.push(Deed::new(others, To::Target));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use super::*;
    use gw_record::world;

    /// As the database in this repository has it.
    fn deeds(id: u32, rank: u32) -> String {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let found = world::skills_by_id(&home, &[id]).unwrap();
        let ranks = |name: &str| if name == DIVINE_FAVOR { 12 } else { rank };
        let read = read(id, &found[0], ranks, range::exact::LONGBOW).unwrap();
        format!("{:?}", read.skill)
    }

    fn assert_has(id: u32, rank: u32, wanted: &[&str]) {
        let text = deeds(id, rank);
        for wanted in wanted {
            assert!(text.contains(wanted), "{wanted} is not in {text}");
        }
    }

    /// https://wiki.guildwars.com/wiki/Weapon_spell: 8 s and 4% for each of 14 ranks more are 12.48 s, "rounded to the nearest whole
    /// number".
    #[test]
    fn a_weapon_spell_stays_whole_seconds() {
        assert_has(964, 14, &["lasts: 12s"]);
    }

    /// https://wiki.guildwars.com/wiki/Malign_Intervention: at rank 12 for 17 s, and a masterless bone horror of level 14 if the target
    /// dies. It once called a spirit to its user.
    #[test]
    fn malign_intervention_leaves_a_masterless_horror_on_death() {
        let wanted = &[
            "aim: Foe",
            "MoreHealing(-20)",
            "lasts: 17s",
            "(Dies, ",
            "is_free: true",
            "level: 14",
        ];
        assert_has(122, 12, wanted);
        assert!(!deeds(122, 12).contains("Summon("));
    }

    /// https://wiki.guildwars.com/wiki/Keystone_Signet: it recharges "all your other signets", so it is not ready again itself.
    #[test]
    fn keystone_signet_recharges_only_the_others() {
        assert_has(63, 12, &["Recharge(OthersOf(Signet), 100)"]);
    }

    /// Summon Spirits gave 87 health in all recordings. Shielding Hands also helps against stolen health.
    #[test]
    fn spirits_and_stolen_health_go_by_the_wiki() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let basics = world::basics(&home).unwrap();
        let summons = &["CallSpirits", "GainHealth(87)"];
        assert_has(2100, basics.rank_of_title("Allegiance rank"), summons);
        let vampirism = &["StealHealth(15)", "heals_master: 20"];
        assert_has(2110, basics.rank_of_title("Sunspear rank"), vampirism);
        assert_has(299, 12, &["LessPointsAndStolen(15)"]);
        assert_has(1152, 0, &["StrikeTwice(100)", "lasts: 30s"]);
    }

    /// Word of Healing and Final Thrust do more to somebody below 50% health, Wielder's Boon and Mending Grip with a weapon spell on the
    /// target. It does not matter how whoever uses them is.
    #[test]
    fn a_condition_about_the_target_goes_by_the_target() {
        let below = "only_if: Always, against: [HealthBelow(50)]";
        assert_has(282, 12, &[below]);
        assert_has(385, 12, &[below]);
        let with_weapon = "only_if: Always, against: [Has(Weapon)]";
        assert_has(1265, 12, &[with_weapon]);
        assert_has(2202, 12, &[with_weapon]);
    }

    /// Recorded: one heal of Word of Healing, but two of Wielder's Boon, which the wiki tells too.
    #[test]
    fn only_some_skills_do_in_one_what_they_do_more() {
        let joins = |id| deeds(id, 12).matches("joins: true").count();
        assert_eq!(joins(282), 1);
        assert_eq!(joins(1225), 1);
        assert_eq!(joins(1265), 0);
    }

    /// The numbers are those of the wiki for these ranks.
    #[test]
    fn skills_do_what_the_database_says() {
        // Shelter: 10% of the health at most, and at rank 0 the spirit pays 75
        assert_has(982, 0, &["Limit { percent: 10, costs: 75 }", "Ritual"]);
        assert_has(911, 12, &["Less(15)"]);
        assert_has(1249, 12, &["Block { percent: 75, costs: 60 }"]);
        // Signet of Spirits: 3 spirits. Their attacks ignore armor
        assert_has(1239, 12, &["count: 3", "None)]", "Signet"]);
        // Painful Bond goes by the attacks of spirits, on all that are nearby
        assert_has(1237, 12, &["StruckBySpirit", "range: 252.0", "Hex"]);
        // Depravity: "that foe and one nearby foe"
        assert_has(
            820,
            12,
            &["to: Holder", "SomeAroundHolder { range: 252.0, most: 1 }"],
        );
        // Power Drain gives energy only if the target was casting a spell, also if it could not be interrupted
        assert_has(
            25,
            12,
            &["only_spells: true", "GainEnergy", "[CastingSpell]"],
        );
        // Spirit Rift: 3 s later
        assert_has(910, 12, &["Later(3s", "Lightning", "CrackedArmor"]);
        assert_has(1240, 12, &["EasyRituals"]);
        assert_has(
            54,
            12,
            &["SlowerMove(50)", "SlowerAttack(50)", "HealthPips(-"],
        );
    }

    /// https://wiki.guildwars.com/wiki/Ride_the_Lightning: 10...58 lightning damage for a foe, and those adjacent are blind
    #[test]
    fn ride_the_lightning_goes_to_a_foe() {
        let rides = [
            "aim: Foe",
            "Damage(58, Some(Lightning)), to: Target",
            "Blind",
        ];
        assert_has(836, 12, &rides);
    }

    /// Energy Surge: the others nearby get three quarters of the damage, and the target does not get it twice.
    #[test]
    fn others_get_a_part_of_what_the_target_gets() {
        // 10 energy at most, 7 for each of them, and 52 is three quarters of 70. The game rounds down: in recordings it is 57 of 77
        let text = deeds(39, 15);
        for part in [
            "each: Points(7), of: EnergyLost, most: Some(70)",
            "with_target: false",
            "each: Percent(525), of: EnergyLost, most: Some(52)",
        ] {
            assert!(text.contains(part), "{part} is not in {text}");
        }
    }

    /// Divine Favor 12 gives 38. The game has 30 to 80 for Orison of Healing and 20 to 120 for Healing Burst, at the ranks 0 to 15,
    /// so 90 and 140 at rank 18. Healing Burst heals the target for 140 at rank 18, and those around it only for the 38.
    #[test]
    fn spells_of_monks_heal_more_with_divine_favor() {
        assert_has(281, 18, &["Heal(90), to: Target", "Heal(38), to: Target"]);
        let burst = [
            "Heal(140), to: Target",
            "Heal(38), to: Target",
            "Heal(38), to: PartyOfTarget",
        ];
        assert_has(1118, 18, &burst);
    }

    /// https://wiki.guildwars.com/wiki/Healing_Ring: a spell without a target heals whoever uses it. Draw Conditions has another ally
    /// as its target, and the health for its user is no healing.
    #[test]
    fn divine_favor_heals_the_user_of_a_spell_without_a_target() {
        let heavens_delight = deeds(1117, 12);
        assert!(
            heavens_delight.contains("Heal(38), to: Own"),
            "{heavens_delight}"
        );
        let (draw_conditions, spear_of_light) = (311, 1130);
        assert_has(
            draw_conditions,
            12,
            &["Heal(38), to: Target", "GainHealth("],
        );
        assert!(!deeds(spear_of_light, 12).contains("Heal(38)"));
    }

    /// From the pages of these skills in the wiki.
    #[test]
    fn skills_of_ritualists_and_monks_depend_on_what_the_wiki_says() {
        // The ashes are held by their user alone, and everybody in the party is healed when they are dropped
        let kaolai = deeds(1219, 12);
        assert!(kaolai.contains("(Dropped, Deed { what: Heal("), "{kaolai}");
        assert_eq!(kaolai.matches("Leaves(").count(), 1, "{kaolai}");
        // Half of the health is lost first, and the other one gets as much as is left
        let flesh = deeds(791, 12);
        let (loses, revives) = (flesh.find("LosePart(50)"), flesh.find("health: None"));
        assert!(loses.unwrap() < revives.unwrap(), "{flesh}");
        // Weapon of Quickening is for spells and binding rituals, Brutal Weapon for those without enchantments
        let quickening = [
            "FasterRecharge(Spells, 33)",
            "FasterRecharge(Kind(Ritual), 33)",
        ];
        assert_has(1268, 12, &quickening);
        assert_has(
            1258,
            12,
            &["gives_while: [(NotEnchanted, StrikeHarder(13))]"],
        );
        assert_has(962, 12, &["to: NearestAnySpirit", "of: HealthLost"]);
        assert_has(916, 12, &["only_if: SpiritOrCorpseNear"]);
        assert_has(1251, 12, &["of: SecondAlive"]);
        assert_has(
            1114,
            12,
            &["counts: Some(WouldTake(50))", "times: Some(10)"],
        );
        assert_has(964, 12, &["counts: Some(WouldLoseToFoe)", "times: Some(1)"]);
        assert_has(848, 12, &["counts: Some(Lessened)"]);
        assert_has(1255, 12, &["All([", "of: KnockedDown"]);
    }

    #[test]
    fn only_some_spells_are_projectiles() {
        let ice_spear = 214;
        assert_has(ice_spear, 12, &["flies: true"]);
        assert_has(39, 12, &["flies: false"]);
    }

    /// Vapor Blade has 111 at rank 12 and 50% less against the enchanted, and Breath of Fire burns 5 times.
    #[test]
    fn some_damage_goes_by_the_target_by_overcast_or_by_time() {
        let blade = [
            "Damage(111, Some(Cold)), to: Target, only_if: NotEnchanted",
            "Damage(56, Some(Cold)), to: Target, only_if: Enchanted",
        ];
        assert_has(866, 12, &blade);
        assert_has(842, 12, &["only_if: Overcast"]);
        assert_has(185, 12, &["LessEnergy"]);
        // Channeled Strike does the second hit only for somebody who holds an item, such as the ashes of a spirit
        let strike = [
            "Damage(77, Some(Lightning)), to: Target, only_if: Always",
            "Damage(29, Some(Lightning)), to: Target, only_if: Own(Has(Item))",
        ];
        assert_has(1225, 12, &strike);
        let fire = deeds(1094, 12);
        assert_eq!(fire.matches("Damage(34").count(), 5, "{fire}");
    }

    /// Energy Surge is a spell, and Enfeebling Touch needs somebody next to its user.
    #[test]
    fn spells_reach_as_far_as_in_recordings_and_touches_do_not() {
        assert_has(39, 12, &["range: 1248.0, effect"]);
        let enfeebling_touch = 1079;
        assert_has(enfeebling_touch, 12, &["range: 144.0, effect"]);
        // Half of 1248 and of a longbow's 1498
        let (healing_whisper, point_blank_shot) = (958, 407);
        assert_has(healing_whisper, 12, &["range: 624.0, effect"]);
        assert_has(point_blank_shot, 12, &["range: 749.0, effect"]);
    }

    /// https://wiki.guildwars.com/wiki/Cyclone_Axe and Triple Chop hit all around their user, and
    /// https://wiki.guildwars.com/wiki/Barrage the target and up to 5 next to it.
    #[test]
    fn some_attack_skills_hit_several_foes() {
        assert_has(
            330,
            12,
            &["StrikeHarder(10), to: Target", "StrikeAll(166.0)"],
        );
        let triple_chop = deeds(992, 12);
        assert_eq!(triple_chop.matches("StrikeHarder(34)").count(), 1);
        assert!(triple_chop.contains("StrikeAll(166.0)"), "{triple_chop}");
        assert_has(
            395,
            12,
            &["to: Target", "StrikeMore { most: 5, range: 166.0 }"],
        );
    }

    /// https://wiki.guildwars.com/wiki/Afflicted_Soul_Explosion
    #[test]
    fn afflicted_explode_by_their_level() {
        for (level, points) in [(20, 75), (24, 90), (28, 105)] {
            let fighter = || Fighter::new(level.into());
            let expected = fighter().explodes(points, 240.0);
            assert_eq!(
                format!("{:?}", explodes(fighter(), level)),
                format!("{expected:?}")
            );
        }
    }

    #[test]
    fn heroes_protect_each_other_and_their_minions() {
        // "Stand Your Ground!", Blood Bond, Boon of Creation and Spirit's Gift
        assert_has(1589, 15, &["ArmorStanding(24)", "Party(1012.0)"]);
        let hex = "FoesAround { range: 166.0, with_target: true";
        assert_has(835, 15, &["Struck, Deed { what: GainHealth(20)", hex]);
        assert_has(1230, 15, &["Creates, Deed { what: GainEnergy(6)"]);
        let gift = "Creates, Deed { what: GainHealth(50), to: AlliesAround(252.0)";
        assert_has(1480, 15, &[gift]);
    }

    /// Called Shot does nothing that is simulated, but it is an attack.
    #[test]
    fn an_attack_skill_always_strikes() {
        assert_has(403, 12, &["StrikeHarder(0)", "Attack"]);
    }

    /// At Domination Magic 12: Spiritual Pain has 63 for the target, and 105 only for spirits and minions around it. Cry of
    /// Frustration does nothing at all to a foe that uses no skill, nor to those around it.
    #[test]
    fn some_damage_is_only_against_some() {
        let pain = [
            "Damage(63, None), to: Target, only_if: Always, against: []",
            "Damage(105, None), to: FoesAround { range: 322.0, with_target: true, most: None }, only_if: Always, against: [Summoned]",
        ];
        assert_has(1336, 12, &pain);
        let cry = [
            "Interrupt { only_spells: false }, to: Target, only_if: Always, against: [Casting]",
            "Damage(63, None), to: Target, only_if: Always, against: [Casting]",
            "with_target: false, most: None }, only_if: UsedSkill",
        ];
        assert_has(57, 12, &cry);
    }

    /// Mistrust takes 66 from the target and 50 from those nearby when a spell fails. Panic is on all nearby.
    #[test]
    fn some_hexes_wait_for_spells_and_skills() {
        let mistrust = [
            "gives: [SpellFails]",
            "(SpellFailed, Deed { what: Damage(66, None), to: Target",
            "(SpellFailed, Deed { what: Damage(50, None), to: FoesAround { range: 252.0, with_target: false",
        ];
        assert_has(979, 12, &mistrust);
        let panic = deeds(52, 12);
        assert!(panic.contains("UsesSkill, Deed { what: Interrupt { only_spells: false }"));
        let on_all = "}), to: FoesAround { range: 252.0, with_target: true";
        assert!(panic.contains(on_all), "{panic}");
    }

    /// Death Magic 12 raises level 14: 20 x 14 + 80 health, 3.75 x 14 + 5 armor, and 2 + 12 / 2 can be there.
    /// The wiki has 12 to 35 damage at level 14, and 35 is a critical hit: 25 without the 41% more.
    #[test]
    fn a_bone_fiend_has_the_numbers_of_the_wiki() {
        assert_has(84, 12, &["level: 14, armor: 43", "health: 360", "most: 8"]);
        assert_has(84, 12, &["weapon: (12, 25)", "strike_level: Some(60)"]);
    }

    /// Rank 12 has shambling horrors of level 14 that leave a jagged one of level 12. https://wiki.guildwars.com/wiki/Shambling_Horror
    /// has 11 to 29 damage and 58 armor, and https://wiki.guildwars.com/wiki/Jagged_horror 8 to 22 and 50.
    #[test]
    fn minions_differ_in_what_they_do() {
        let shambling = deeds_of("Animate Shambling Horror", 12);
        for part in [
            "Raise(Minion",
            "level: 14, armor: 58",
            "weapon: (11, 21)",
            "(Dies, Deed { what: Spawn(Minion",
        ] {
            assert!(shambling.contains(part), "{part} is not in {shambling}");
        }
        for part in ["level: 12, armor: 50", "weapon: (8, 16)", "Bleeding"] {
            assert!(shambling.contains(part), "{part} is not in {shambling}");
        }
        assert!(deeds_of("Animate Bone Minions", 12).contains("count: 2"));
        assert!(deeds_of("Animate Flesh Golem", 12).contains("is_only_one: true"));
    }

    /// What helps the user goes to the user, and the rest to the foe that the pet hits. Comfort Animal brings a dead pet back.
    #[test]
    fn skills_for_pets_wait_for_the_pet_or_help_it() {
        let ferocious = deeds_of("Ferocious Strike", 12);
        for part in [
            "PetAttack",
            "lasts: 10s",
            "GainEnergy(",
            "to: Own",
            "times: Some(1)",
            "to: Pet",
        ] {
            assert!(ferocious.contains(part), "{part} is not in {ferocious}");
        }
        let comfort = deeds_of("Comfort Animal", 12);
        assert!(
            comfort.contains("RevivePet(") && comfort.contains("to: Pet"),
            "{comfort}"
        );
    }

    /// Each of them has words of its own for something that others do too.
    #[test]
    fn what_only_a_few_skills_do_is_read_too() {
        let has = |name: &str, parts: &[&str]| {
            let deeds = deeds_of(name, 12);
            for part in parts {
                assert!(deeds.contains(part), "{name}: {part} is not in {deeds}");
            }
        };
        // 10 energy for each hex and condition removed
        has(
            "Purge Signet",
            &["LoseEnergy(0), to: Own", "each: Points(10), of: Removed"],
        );
        has("Discord", &["against: [SufferingAndMore]"]);
        // Spells always, other skills only of those with a hex
        let disrupts = "Interrupt { only_spells: false }, to: Target, only_if: Always, against: [HexedCasting]";
        has("Signet of Disruption", &["only_spells: true", disrupts]);
        // One condition for each attack skill
        has(
            "Assassin's Remedy",
            &[
                "RemoveCondition(1, None)",
                "counts: Some(Uses(Kind(Attack)))",
            ],
        );
        // Only the spell itself is kept from being ready
        has("Auspicious Incantation", &["of: Cost", "Disable(LastUsed"]);
        has(
            "Destructive Was Glaive",
            &["(Dropped, Deed { what: Damage("],
        );
    }

    /// Meteor Shower goes on for 9 s, and nobody lies there that long. Mend Condition takes one condition and not all.
    #[test]
    fn some_numbers_are_not_about_one_time_alone() {
        let has = |name: &str, part: &str| {
            let deeds = deeds_of(name, 12);
            assert!(deeds.contains(part), "{name}: {part} is not in {deeds}");
        };
        has("Meteor Shower", "KnockDown(2s)");
        has(
            "Shield of Judgment",
            "(HitByAttack, Deed { what: KnockDown(2s)",
        );
        has("Backbreaker", "KnockDown(4s)");
        has("Mend Condition", "RemoveCondition(1, None)");
        has("Purge Conditions", "RemoveConditions");
        has("Weapon of Fury", "GainEnergy(1), to: Holder");
    }

    /// Rarer ones, with what each of them is about.
    #[test]
    fn what_hardly_any_skill_does_is_read_too() {
        for (name, part) in [
            (
                "Scourge Healing",
                "(Healed, Deed { what: Damage(67, Some(Holy)), to: Target",
            ),
            ("Dwayna's Sorrow", "to: AlliesAround(252.0)"),
            ("Viper's Defense", "StepAway(252.0)"),
            (
                "Blood Bond",
                "(Dies, Deed { what: Heal(84), to: AlliesAroundHolder(166.0)",
            ),
            ("Frozen Soil", "Cannot(Revives)"),
            ("Teinai's Heat", "(Suffers(Weakness), SlowerAttack(33))"),
            (
                "Mantra of Persistence",
                "KindOfAttribute(Hex, \"Illusion Magic\")",
            ),
            ("Deny Hexes", "of: Recharging(Of(\"Divine Favor\"))"),
            ("Vengeance", "(Ends, Deed { what: Destroy, to: Holder"),
            ("Balthazar's Pendulum", "Immune(KnockDown)"),
        ] {
            let deeds = deeds_of(name, 12);
            assert!(deeds.contains(part), "{name}: {part} is not in {deeds}");
        }
    }

    /// All numbers are those of the wiki for rank 12.
    #[test]
    fn traps_wells_and_wards_wait_for_those_in_their_place() {
        let (spike_trap, well_of_suffering, against_elements) = (461, 93, 175);
        let trap = [
            // Two times: when it goes off and a second later
            "Lay([Deed { what: Damage(34, ",
            "Deed { what: Later(1s, [Deed { what: Damage(34, ",
            "Crippled",
            "KnockDown(2s)",
            "Trap",
        ];
        assert_has(spike_trap, 12, &trap);
        let well = [
            "Place(Zone { range: 322.0, lasts: 26s, is_for: Foes",
            "HealthPips(-5.0)",
            "needs_corpse: true",
            // Where the corpse was
            "to: Target",
        ];
        assert_has(well_of_suffering, 12, &well);
        let ward = [
            "is_for: Allies",
            "ArmorAgainstElements(24)",
            "to: Own",
            "needs_corpse: false",
        ];
        assert_has(against_elements, 12, &ward);
    }

    /// Lightning Touch hits the others next to the target too, but nobody twice. Splinter Weapon hits those next to the foe that
    /// was hit, and not that one. Draw Conditions heals for each condition.
    #[test]
    fn what_happens_around_the_target_does_not_happen_to_it_twice() {
        let touch = deeds(232, 12);
        assert_eq!(touch.matches("Damage(50").count(), 2, "{touch}");
        assert!(!touch.contains("with_target: true"), "{touch}");
        let splinter = [
            "(Hits, Deed { what: Damage(41, None), to: FoesAround { range: 166.0, with_target: false",
            "times: Some(4)",
        ];
        assert_has(792, 12, &splinter);
        assert_has(311, 12, &["each: Points(22), of: Removed"]);
    }

    /// Diversion waits 6 s for the next skill, which then takes 47 s longer at rank 12. Blood is Power is not for oneself.
    #[test]
    fn some_skills_change_what_others_can_do() {
        let diversion = ["lasts: 6s", "Disable(LastUsed, 47s)", "times: Some(1)"];
        assert_has(30, 12, &diversion);
        assert_has(119, 12, &["EnergyPips(5.0)", "aim: OtherAlly"]);
        // Frenzy: 135% of the usual damage
        assert_has(346, 12, &["FasterAttack(33)", "MoreDamage(35)"]);
        let more = |of| format!("MoreRanks(One({of:?}), 2)");
        let masochism = [more("Death Magic"), more("Soul Reaping")];
        assert_has(2139, 12, &[&masochism[0], &masochism[1]]);
    }

    /// "Will not activate skills that increase attack speed with no other benefit", https://wiki.guildwars.com/wiki/Hard_mode. Primal
    /// Rage makes them walk faster too, and recorded ones used it. Turtle Shell is always there.
    #[test]
    fn foes_leave_out_skills_that_are_no_use_to_them() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let is_left_out = |name: &str, is_hard| {
            let id = gw_data::skills::by_name(name).next().unwrap();
            let found = world::skills_by_id(&home, &[id.0]).unwrap();
            is_not_used_by_foes(&found[0], is_hard)
        };
        for speeds in [
            "Frenzy",
            "Flail",
            "Flurry",
            "Tiger's Fury",
            "Burst of Aggression",
        ] {
            assert!(is_left_out(speeds, true), "{speeds}");
            assert!(!is_left_out(speeds, false), "{speeds}");
        }
        assert!(is_left_out("Turtle Shell", true));
        assert!(is_left_out("Turtle Shell", false));
        for helps in [
            "Primal Rage",
            "Lightning Reflexes",
            "Call of Haste",
            "Shadow Form",
            "Signet of Rage",
        ] {
            assert!(!is_left_out(helps, true), "{helps}");
        }
    }

    fn deeds_of(name: &str, rank: u32) -> String {
        let id = gw_data::skills::by_name(name).next().unwrap();
        deeds(id.0, rank)
    }

    /// https://wiki.guildwars.com/wiki/Shadow_damage ignores armor, as damage without a kind does. Holy damage keeps its kind, also
    /// where the database says that it ignores armor, because minions take twice as much of it. Dark damage does not ignore armor.
    #[test]
    fn damage_that_ignores_armor_is_told_apart() {
        let has = |name, wanted: &str| {
            let deeds = deeds_of(name, 12);
            assert!(deeds.contains(wanted), "{name}: {deeds}");
        };
        has("Touch of Agony", ", None)");
        has("Ray of Judgment", ", Some(Holy))");
        has("Banishing Strike", ", Some(Holy))");
        has("Lightbringer's Gaze", ", Some(Other))");
    }

    /// Holy Wrath gives back a part of the damage, but no more than its number, whatever the number of its hits is. Melandru's
    /// Arrows do two things in one, because a second one of the same skill would take the place of the first.
    #[test]
    fn some_skills_wait_for_more_than_one_thing_or_have_a_limit() {
        let wrath = deeds_of("Holy Wrath", 12);
        assert!(
            wrath.contains("each: Percent(66), of: Damage, most: Some(41)"),
            "{wrath}"
        );
        assert_eq!(
            deeds_of("Melandru's Arrows", 12)
                .matches("lasts: 18s")
                .count(),
            1
        );
        // Patient Spirit heals after 2 s, and not if it was taken away before
        let patient = deeds_of("Patient Spirit", 12);
        assert!(
            patient.contains("(RunsOut, Deed { what: Heal("),
            "{patient}"
        );
        assert!(deeds_of("Divine Intervention", 12).contains("Survives("));
        let epidemic = deeds_of("Epidemic", 12);
        assert!(
            epidemic.contains("SpreadConditions(166.0), to: Target"),
            "{epidemic}"
        );
    }

    /// Numbers of the wiki for rank 12.
    #[test]
    fn the_last_skills_do_what_the_wiki_says() {
        let has = |name: &str, wanted: &[&str]| {
            let text = deeds_of(name, 12);
            for part in wanted {
                assert!(text.contains(part), "{part} is not in {name}: {text}");
            }
        };
        // Around both, but not twice around the same one
        let around_ally = "with_target: false, most: None }, only_if: OtherTarget";
        has("Stone Sheath", &["Damage(59, Some(Earth))", around_ally]);
        has("Preservation", &["heals_ally: Some((94, 4s))"]);
        has("Animate Flesh Golem", &["corpses: 3"]);
        has(
            "Empowerment",
            &["(Has(Item), Health(39))", "(Has(Item), Energy(10))"],
        );
        has(
            "Nature's Renewal",
            &["SlowerCast(Kind(Hex), 100)", "DoubleUpkeep"],
        );
        // At level 24 the wiki has 90 and 71
        has("Unbalancing Soul Explosion", &["Damage(90, Some(Blunt))"]);
        has("Plague Spring", &["Damage(71, None)"]);
        has("Order of Apostasy", &["RemovedOf(Monk)", "Percent(4)"]);
        has("Complicate", &["Disable(LikeInterrupted, 11s)"]);
        has(
            "Signet of Strength",
            &["StrikeHarder(5)", "counts: Some(Hits)"],
        );
        // Used on oneself, although it brings somebody back
        has("Unyielding Aura", &["ReviveOneHere", "aim: Own"]);
        // The hex that it leaves itself does not count
        let mirror = deeds_of("Mirror of Ice", 12);
        let place = |part| mirror.find(part).unwrap();
        assert!(place("HexNear(\"Water Magic\"") < place("SlowerMove(66)"));
    }

    /// Those of fighters with weapons, with numbers of the wiki for rank 12.
    #[test]
    fn skills_for_weapons_do_what_the_wiki_says() {
        let has = |name: &str, wanted: &[&str]| {
            let text = deeds_of(name, 12);
            for part in wanted {
                assert!(text.contains(part), "{part} is not in {name}: {text}");
            }
        };
        // "Half the normal range", and Scorpion Wire waits for 75 feet
        has("Crippling Dagger", &["range: 624.0"]);
        has("Scorpion Wire", &["range: 624.0", "Apart(900)"]);
        has("Throw Dirt", &["range: 144.0"]);
        // A hit of its own, against which armor counts
        let kindle = [
            "(Hits, Deed { what: Damage(20, Some(Fire)), to: Target",
            "lasts: 24s",
        ];
        has("Kindle Arrows", &kindle);
        assert!(!deeds_of("Kindle Arrows", 12).contains("StrikeHarder"));
        // The one who has blocked bleeds, and not the archer
        let glass = deeds_of("Glass Arrows", 12);
        let bleeds = glass.split("(IsBlocked").nth(1).unwrap();
        let to = bleeds.split("to: ").nth(1).unwrap();
        assert!(to.starts_with("Target"), "{glass}");
        assert_eq!(glass.matches("lasts: 30s").count(), 2, "{glass}");
        // Everybody by the own steps
        let steps =
            "(EachSecond, Deed { what: GainHealth(13), to: Holder, only_if: HolderIs(Moving)";
        has("\"Fall Back!\"", &[steps, "counts: Some(Hits)"]);
        has("\"Incoming!\"", &[steps]);
        has("Focused Shot", &["Disable(OthersOf(Attack), 5s)"]);
        // Dagger attacks can still be used after it
        let collapse = r#"Disable(AttacksNotOf("Dagger Mastery"), 10s)"#;
        has("Wastrel's Collapse", &[collapse]);
        has("Locust's Fury", &["DaggersStrikeTwice(50)"]);
        // What it does itself has a limit, and not what is done to it
        has("Shadow Form", &["DealsAtMost(21)"]);
        assert!(!deeds_of("Shadow Form", 12).contains(" Limit("));
        for only_spells in [
            "Broad Head Arrow",
            "Choking Gas",
            "Concussion Shot",
            "Maelstrom",
        ] {
            has(only_spells, &["Interrupt { only_spells: true }"]);
        }
        has(
            "Savage Shot",
            &[
                "Interrupt { only_spells: false }",
                "against: [CastingSpell]",
            ],
        );
        has(
            "Defensive Stance",
            &["each: Points(1), of: OtherSkill(MeleeAttacks), most: Some(3)"],
        );
        has(
            "Protector's Defense",
            &[
                "BlockAround { percent: 75, range: 166.0 }",
                "counts: Some(Moves)",
            ],
        );
    }

    /// Numbers of the wiki for rank 12, or for the highest rank of a title.
    #[test]
    fn skills_of_players_do_what_the_wiki_says() {
        let has = |name: &str, wanted: &[&str]| {
            let text = deeds_of(name, 12);
            for part in wanted {
                assert!(text.contains(part), "{part} is not in {name}: {text}");
            }
        };
        // Three arrows with 25% less damage each
        has("Triple Shot", &["Thrice", "StrikePercent(-25)"]);
        // 2 for each rank of Divine Favor
        has("Seed of Life", &["Heal(24)"]);
        // Both at once, more when drunk
        has(
            "Drunken Master",
            &[
                "[FasterMove(15), FasterAttack(15)]",
                "[FasterMove(33), FasterAttack(33)]",
            ],
        );
        has("Swirling Aura", &["[HealthPips(5.0), BlockShots(50)]"]);
        has(
            "Well of Ruin",
            &["needs_corpse: true, without_corpse: Some(66)"],
        );
        has(
            "Pain Inverter",
            &["Percent(140), of: DamageDealt, most: Some(80)"],
        );
        has(
            "Ebon Battle Standard of Wisdom",
            &["HalfRecharge(Spells, 60)"],
        );
        has("Agony", &["hurts_foes: Some(9)"]);
        has(
            "Necrotic Traversal",
            &["needs_corpse: true, without_corpse: Some(22)"],
        );
        has(
            "Hex Eater Signet",
            &["RemoveHex, to: HexedOfParty { range: 166.0, most: 4 }"],
        );
        has("Spirit to Flesh", &["aim: Spirit"]);
        has("Revive Animal", &["aim: Own"]);
        has(
            "Volfen Blessing",
            &[
                "InForm { armor: Some(80), health: Some(700) }",
                "HealthPips(4.0)",
            ],
        );
        // The first one with this name is from a quest
        let bear = deeds(2374, 12);
        assert!(bear.contains("InForm { armor: Some(100)"), "{bear}");
        has(
            "Lightbringer",
            &[
                "DealsPercentAgainst(\"Demon\", 40)",
                "LessFromCreature(\"Demon\", 8)",
            ],
        );
        has("Rebel Yell", &["MoreAdrenalineFrom(\"Charr\", 100)"]);
        // Game type 4 is another ally
        has("Imbue Health", &["aim: OtherAlly", "most: Some(300)"]);
    }

    /// Critical Agility stays 4 s, and one more for each rank of Critical Strikes, whatever the rank of its title is.
    #[test]
    fn a_number_can_go_by_another_attribute_than_the_skill() {
        let id = gw_data::skills::by_name("Critical Agility")
            .next()
            .unwrap()
            .0;
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let found = world::skills_by_id(&home, &[id]).unwrap();
        let ranks = |name: &str| if name == "Critical Strikes" { 12 } else { 10 };
        let read = read(id, &found[0], ranks, range::exact::LONGBOW).unwrap();
        let text = format!("{:?}", read.skill);
        assert!(text.contains("lasts: 16s"), "{text}");
    }
}
