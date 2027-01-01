//! What the words mean that the database uses to say when, for whom and how often something happens.

use gw_core::{Profession, range};
use gw_sim::fight::{
    Condition, DamageKind, Each, Immune, OnlyIf, Per, SkillKind, When, Which, While,
};

pub const ATTRIBUTES: [&str; 42] = [
    "Air Magic",
    "Axe Mastery",
    "Beast Mastery",
    "Blood Magic",
    "Channeling Magic",
    "Command",
    "Communing",
    "Critical Strikes",
    "Curses",
    "Dagger Mastery",
    "Deadly Arts",
    "Death Magic",
    "Divine Favor",
    "Domination Magic",
    "Earth Magic",
    "Earth Prayers",
    "Energy Storage",
    "Expertise",
    "Fast Casting",
    "Fire Magic",
    "Hammer Mastery",
    "Healing Prayers",
    "Illusion Magic",
    "Inspiration Magic",
    "Leadership",
    "Marksmanship",
    "Motivation",
    "Mysticism",
    "Protection Prayers",
    "Restoration Magic",
    "Scythe Mastery",
    "Shadow Arts",
    "Smiting Prayers",
    "Soul Reaping",
    "Spawning Power",
    "Spear Mastery",
    "Strength",
    "Swordsmanship",
    "Tactics",
    "Water Magic",
    "Wilderness Survival",
    "Wind Prayers",
];
const PROFESSIONS: [(&str, Profession); 10] = [
    ("Warrior", Profession::Warrior),
    ("Ranger", Profession::Ranger),
    ("Monk", Profession::Monk),
    ("Necromancer", Profession::Necromancer),
    ("Mesmer", Profession::Mesmer),
    ("Elementalist", Profession::Elementalist),
    ("Assassin", Profession::Assassin),
    ("Ritualist", Profession::Ritualist),
    ("Paragon", Profession::Paragon),
    ("Dervish", Profession::Dervish),
];

/// Under what condition or how often something is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sense {
    Always,
    If(OnlyIf),
    /// As long as something is so.
    While(While),
    /// `each` is `None` if it is the amount of the effect. Otherwise that is the most, unless the text has another one.
    Count {
        each: Option<Each>,
        of: Per,
        most: Option<u32>,
    },
}

/// `None` for what is not simulated.
pub fn sense(text: &str) -> Option<Sense> {
    if let Some(count) = count(text) {
        return Some(count);
    }
    if let Some(part) = part_of_damage(text) {
        return Some(part);
    }
    let own = |when| Some(Sense::While(when));
    match text {
        "you are Overcast" | "you were Overcast" | "you are Overcast, not spirits" => {
            return own(While::Overcast);
        }
        "below 50% health" | "you are below 50% health" | "your health is below 50%" => {
            return own(While::HealthBelow(50));
        }
        "while moving" => return own(While::Moving),
        "while not moving" => return own(While::Standing),
        "you are enchanted" | "while you are enchanted" | "while enchanted" => {
            return own(While::Enchanted(1));
        }
        "you are not enchanted" | "while not enchanted" => return own(While::NotEnchanted),
        "you have a condition" => return own(While::Suffering),
        "below 75% health when used" => return own(While::HealthBelow(75)),
        "you are hexed" => return own(While::Hexed),
        // Such as the ashes of a spirit. A weapon is none
        "holding an item" => return own(While::Has(SkillKind::Item)),
        "you are attacking" | "while attacking" | "while you are attacking" => {
            return own(While::Attacking);
        }
        "you have a preparation active" => return own(While::Has(SkillKind::Preparation)),
        "you are enchanted, after a lead attack" => return own(While::Enchanted(1)),
        "ally is hexed or has a condition" => return own(While::HexedOrSuffering),
        "your health is above 90%" => return own(While::HealthAbove(90)),
        "you are in a stance" | "in a stance" => return own(While::Has(SkillKind::Stance)),
        "you are not in a stance" => return own(While::Without(SkillKind::Stance)),
        "you are under a weapon spell" | "ally is under a weapon spell" => {
            return own(While::Has(SkillKind::Weapon));
        }
        "you are under a chant or shout"
        | "you are under a shout or chant"
        | "under a chant or shout"
        | "under a shout or chant" => {
            return own(While::Has(SkillKind::Shout));
        }
        _ => {}
    }
    let only = |only_if| Some(Sense::If(only_if));
    match text {
        "an enchantment was removed"
        | "a hex was removed"
        | "a hex was removed from the ally"
        | "a condition was removed"
        | "a Dervish enchantment was removed"
        | "a Mesmer hex was removed"
        | "an enchantment is removed"
        | "a condition is removed"
        | "a hex is removed" => return only(OnlyIf::Removed),
        "no enchantment was removed" => return only(OnlyIf::NothingRemoved),
        "you have less health than that ally" => return only(OnlyIf::LessHealth),
        "foe is not enchanted when hexed" | "main foe is not enchanted when hexed" => {
            return only(OnlyIf::NotEnchanted);
        }
        "you have more Energy than the foe" => return only(OnlyIf::MoreEnergy),
        "your Health is higher than the foe's" => return only(OnlyIf::MoreHealth),
        "a spell or chant was interrupted"
        | "the action was a spell"
        | "interrupted action was a spell"
        | "interrupted action was a spell; added disable time"
        | "the interrupted action was a spell" => return only(OnlyIf::InterruptedSpell),
        "main foe was using a skill" => return only(OnlyIf::UsedSkill),
        "a skill was interrupted"
        | "interrupted action was a skill"
        | "interrupted skill, additional time"
        | "interrupted action was a skill; added disable time"
        | "interrupted a skill; 20 seconds additional"
        | "the interrupted skill; added disable time"
        | "that skill and all of its attribute"
        | "extra, when a skill is interrupted" => return only(OnlyIf::Interrupted),
        "this attack is blocked" => return only(OnlyIf::Blocked),
        "attack is a critical hit" => return only(OnlyIf::Critical),
        "damage above 50" => return only(OnlyIf::HitForMore(50)),
        "within earshot of a spirit"
        | "a spirit is within earshot"
        | "within earshot of a spirit when cast" => {
            return only(OnlyIf::SpiritNear);
        }
        "within earshot of a spirit or holding a bundle" => return only(OnlyIf::SpiritNearOrItem),
        _ => {}
    }
    // Who chooses a skill sees to it, it is so in every fight, or it is how things are here anyway
    const ANYWAY: [&str; 44] = [
        "wielding",
        "equipped",
        "your weapon deals",
        "follows a",
        "this attack",
        "this skill",
        "this spell",
        "arrows",
        "while maintained",
        "damage and life stealing",
        "non-spirit",
        "not spirits",
        "in range",
        "melee attack",
        "in the ward",
        "inside the well",
        "holding the item",
        "holding a non-dagger weapon",
        "steps to the target",
        "to the target",
        "to target foe",
        "foes with",
        "same as damage prevented",
        "for each such foe hit",
        "for each foe hit",
        "each foe hit",
        "4 or less",
        "7 or less",
        "below 5",
        "not usable on yourself",
        "Strength is 8 or higher",
        "next to each foe",
        "only foes not already",
        "amount is percent of Health",
        "used on a foe",
        "foe hit by a",
        "pet is alive",
        "5 plus 1 per 2 ranks of Energy Storage",
        "around the corpse nearest your target",
        "a skill is being used",
        "dagger attacks",
        "scythe attacks",
        "any foe is in earshot",
        "foe hits you with an attack",
    ];
    ANYWAY
        .iter()
        .any(|it| text.contains(it))
        .then_some(Sense::Always)
}

/// `66% of attack damage, at most this`
fn part_of_damage(text: &str) -> Option<Sense> {
    let percent = text.strip_suffix("% of attack damage, at most this")?;
    Some(Sense::Count {
        each: Some(Each::Percent(percent.parse().ok()?)),
        of: Per::Damage,
        most: None,
    })
}

/// `9 for each point of Energy lost`, `per enchantment on you, 25 at most` and the like.
fn count(text: &str) -> Option<Sense> {
    let place = ["for each ", "for every ", "per "].iter().find_map(|word| {
        let place = text.find(word)?;
        Some((place, place + word.len()))
    });
    let (before, rest) = place.map(|(from, to)| (text[..from].trim(), &text[to..]))?;
    let of = match rest {
        _ if rest.starts_with("point of Energy lost") => Per::EnergyLost,
        _ if rest.starts_with("enchantment on you") => Per::OwnEnchantment,
        _ if rest.starts_with("condition on you") => Per::OwnCondition,
        _ if rest.starts_with("condition on the target foe")
            || rest.starts_with("remaining condition")
            || rest.starts_with("condition on the foe") =>
        {
            Per::ConditionOn
        }
        _ if rest.starts_with("maintained enchantment") => Per::Maintained,
        _ if rest.starts_with("hex on the") => Per::HexOn,
        _ if rest.starts_with("enchantment on the") => Per::EnchantmentOn,
        _ if rest.starts_with("adrenaline skill of the foe") => Per::AdrenalineSkillOn,
        _ if rest.starts_with("ally in earshot") => Per::AllyNear,
        _ if rest.starts_with("foe in the area") => Per::FoeAround(range::AREA as u32),
        _ if rest.starts_with("foe within earshot") => Per::FoeAround(range::exact::EARSHOT as u32),
        _ if rest.starts_with("spirit within earshot") => Per::SpiritNear,
        _ if ["removed", "lost", "acquired", "transferred"]
            .iter()
            .any(|word| rest.contains(word))
            && [
                "hex",
                "enchantment",
                "condition",
                "Necromancer",
                "Mesmer",
                "Dervish",
            ]
            .iter()
            .any(|word| rest.starts_with(word)) =>
        {
            Per::Removed
        }
        _ => return None,
    };
    let each = match before {
        "" => None,
        "one" | "one strike" => Some(Each::Points(1)),
        number => Some(Each::Points(number.parse().ok()?)),
    };
    let most = ["at most ", "maximum "].iter().find_map(|word| {
        let (_, number) = rest.split_once(word)?;
        number.split(' ').next()?.parse().ok()
    });
    let most = most.or_else(|| {
        rest.strip_suffix(" at most")?
            .rsplit(' ')
            .next()?
            .parse()
            .ok()
    });
    Some(Sense::Count { each, of, most })
}

/// Which skills a text is about.
pub fn which(text: &str) -> Option<Which> {
    let has = |word: &str| text.contains(word);
    if let Some(attribute) = ATTRIBUTES.iter().find(|it| has(it)) {
        return Some(if has("spells") {
            Which::SpellsOf(attribute)
        } else {
            Which::Of(attribute)
        });
    }
    if let Some((_, profession)) = PROFESSIONS
        .iter()
        .find(|(name, _)| has(&format!("{name} ")))
    {
        if has("non-") && has("skills") {
            return Some(Which::NotOfProfession(*profession));
        }
        let is_all = !has("enchantment") && !has("hexes") && !has("attributes");
        return is_all.then_some(Which::OfProfession(*profession));
    }
    Some(match text {
        _ if has("non-attack skills") => Which::NotKind(SkillKind::Attack),
        // https://wiki.guildwars.com/wiki/Wastrel's_Collapse
        _ if has("non-dagger attack skills") => Which::AttacksNotOf("Dagger Mastery"),
        _ if has("bow attack") || has("non-spear") => return None,
        _ if has("other attack skills") => Which::OthersOf(SkillKind::Attack),
        _ if has("attack skills") => Which::Kind(SkillKind::Attack),
        _ if has("inside the ward") => Which::All,
        _ if has("trap") => Which::Kind(SkillKind::Trap),
        _ if has("Binding Ritual") => Which::Kind(SkillKind::Ritual),
        // https://wiki.guildwars.com/wiki/Keystone_Signet: it has to recharge itself
        _ if has("other signets") => Which::OthersOf(SkillKind::Signet),
        _ if has("signet") => Which::Kind(SkillKind::Signet),
        _ if has("preparations") => Which::Kind(SkillKind::Preparation),
        _ if has("stances") => Which::Kind(SkillKind::Stance),
        _ if has("shout") || has("chant ") || has("chants") => Which::Kind(SkillKind::Shout),
        _ if has("elite skill") => Which::Elite,
        _ if has("weapon and item spells") || has("half-range") => return None,
        _ if has("enchantment") => Which::Kind(SkillKind::Enchantment),
        _ if has("hexes") => Which::Kind(SkillKind::Hex),
        _ if has("spell") => Which::Spells,
        _ if has("this skill") => Which::This,
        _ if has("all skills except") => Which::AllButThis,
        _ if has("skill") || has("creature") || has("base cost") => Which::All,
        _ => return None,
    })
}

/// The attributes that a text names, such as "Air, Fire, Water and Earth Magic".
pub fn attributes(text: &str) -> Vec<&'static str> {
    if text == "elemental attributes" {
        return attributes("Air, Fire, Water and Earth Magic");
    }
    let names = text.split(", ").flat_map(|part| part.split(" and "));
    let of = |name: &str| {
        let mut all = ATTRIBUTES.iter().copied();
        all.find(|it| *it == name || it.strip_suffix(" Magic") == Some(name))
    };
    names.filter_map(of).collect()
}

/// What has to happen, and how often it can if that is limited.
pub fn when(text: &str) -> Option<(Vec<When>, Option<u32>)> {
    let elements = || {
        [
            DamageKind::Cold,
            DamageKind::Earth,
            DamageKind::Fire,
            DamageKind::Lightning,
        ]
        .map(When::HurtBy)
        .to_vec()
    };
    let (when, times) = match text {
        "attack" | "each attack" => (vec![When::Attacks], None),
        "next attack" | "that interrupt" | "your next attack, within 60 seconds" => {
            (vec![When::Attacks], Some(1))
        }
        "spell" | "use of a spell" | "target casts a spell" => {
            (vec![When::Uses(Which::Spells)], None)
        }
        "elemental spell" => (vec![When::Uses(Which::ElementalSpells)], None),
        "use of an elemental skill" => (vec![When::Uses(Which::Elemental)], None),
        "next spell" => (vec![When::Uses(Which::Spells)], Some(1)),
        "skill use" | "a skill is used" => (vec![When::UsesSkill], None),
        "next skill" | "next skill use within 6 seconds" => (vec![When::UsesSkill], Some(1)),
        "target attacks or uses a skill" => (vec![When::Attacks, When::UsesSkill], None),
        "attack or spell by the ally" | "attack or spell" => {
            (vec![When::Attacks, When::Uses(Which::Spells)], None)
        }
        "next shout or chant" => (vec![When::Uses(Which::Kind(SkillKind::Shout))], Some(1)),
        "next signet" => (vec![When::Uses(Which::Kind(SkillKind::Signet))], Some(1)),
        "each of the next skills" => (vec![When::UsesSkill], None),
        "each attack or skill use" => (vec![When::Acts], None),
        "chant or shout ends on the ally" | "shout or chant ends on the ally" => {
            (vec![When::ShoutEnds], None)
        }
        "you would be knocked down" => (vec![When::KeepsUp], None),
        "you are knocked down" => (vec![When::KnockedDown], None),
        "hits an enchanted ally in melee" => (vec![When::StruckInMelee], None),
        "block of a melee attack" => (vec![When::BlocksMelee], None),
        "your arrow is blocked, while preparation lasts" => (vec![When::IsBlocked], None),
        "hit with a scythe" => (vec![When::Hits], None),
        "critical hit with your arrows" => (vec![When::HitsCritically], None),
        "uses a shout or chant" => (vec![When::Uses(Which::Kind(SkillKind::Shout))], None),
        "struck" | "struck by an attack" => (vec![When::HitByAttack], None),
        "block" | "block of a projectile" => (vec![When::Blocks], None),
        "death" | "death of an enchanted ally" => (vec![When::Dies], None),
        // https://wiki.guildwars.com/wiki/Incendiary_Bonds: "removing the hex before it ends will negate the end effect"
        "after 3 seconds or on death" => (vec![When::RunsOut, When::Dies], None),
        "kill" => (vec![When::Kills], None),
        "critical hit" | "your critical hit" => (vec![When::HitsCritically], None),
        "hit with an attack skill" | "hit of attack skills" => (vec![When::HitsWithSkill], None),
        "each hit" | "ally's attack hit" | "each projectile hit" | "each arrow attack" | "hit" => {
            (vec![When::Hits], None)
        }
        _ if text.starts_with("each physical attack hit") || text.starts_with("each arrow hit") => {
            (vec![When::Hits], None)
        }
        "miss" | "target misses" | "target fails to hit" => (vec![When::Fails], None),
        "knocked down" => (vec![When::KnockedDown], None),
        "takes fire damage" => (vec![When::HurtBy(DamageKind::Fire)], None),
        "taking lightning damage" => (vec![When::HurtBy(DamageKind::Lightning)], None),
        "taking cold damage" => (vec![When::HurtBy(DamageKind::Cold)], None),
        "taking earth damage" => (vec![When::HurtBy(DamageKind::Earth)], None),
        "taking fire damage" => (vec![When::HurtBy(DamageKind::Fire)], None),
        "target takes physical damage" | "hit by physical damage" => {
            (vec![When::HurtBy(DamageKind::Physical)], None)
        }
        "you take elemental damage" => (elements(), None),
        "next damage taken" => (vec![When::Hurt], Some(1)),
        "damage taken" | "target ally takes damage" | "ally takes damage or life steal" => {
            (vec![When::Hurt], None)
        }
        "target hits with an attack" => (vec![When::Hits], None),
        "each arrow shot, even if it misses" | "each attack with a sword" => {
            (vec![When::Hits, When::Fails], None)
        }
        _ if text.starts_with("next attack skill") => (vec![When::HitsWithSkill], Some(1)),
        "damage drops you below 50% health" => (vec![When::BelowHalf], None),
        "enchantment or hex cast on target" => (vec![When::GetsHexOrEnchantment], None),
        "you lose a Dervish enchantment" => (vec![When::LosesEnchantment], None),
        "gains or loses a condition" => (vec![When::GetsCondition], None),
        // The one who holds an item drops it when the time is over at the latest
        "end" | "drop" => (vec![When::Ends], None),
        "hex ends early" => (vec![When::EndsEarly], None),
        "a hex cast on you" => (vec![When::KeepsOffHex], None),
        "your skill targets a foe" => (vec![When::UsesOnFoe(Which::All)], None),
        "your spell targets a foe, within 15 seconds" => {
            (vec![When::UsesOnFoe(Which::Spells)], None)
        }
        "your next Necromancer skill on a foe" => {
            let which = Which::OfProfession(Profession::Necromancer);
            (vec![When::UsesOnFoe(which)], Some(1))
        }
        "your skill on an ally" => (vec![When::UsesOnAlly(Which::All)], None),
        "your Protection or Divine Favor spell on an ally" => {
            let of = |attribute| When::UsesOnAlly(Which::SpellsOf(attribute));
            (vec![of("Protection Prayers"), of("Divine Favor")], None)
        }
        _ => {
            let skills = text.strip_prefix("use of ").or(text.strip_prefix("using "));
            let skills = skills.or(text.strip_prefix("you cast a "))?;
            (vec![When::Uses(which(skills)?)], None)
        }
    };
    Some((when, times))
}

/// What ends something early, and how often that has to happen.
pub fn ends_when(text: &str) -> Option<(u32, When)> {
    Some(match text {
        _ if text.contains("in the ward") => return None,
        "after 10 incoming attacks" => (10, When::Struck),
        "after damage from 10 attacks or spells" => (10, When::Hurt),
        "you successfully hit" | "you hit with an attack" => (1, When::Hits),
        "you attack" => (1, When::Attacks),
        "any of your attacks fails to hit" | "you fail to hit" => (1, When::Fails),
        "you hit a foe" => (1, When::Hits),
        "you use a non-adrenal skill" => (1, When::Uses(Which::NotAdrenal)),
        "you become hexed or enchanted" => (1, When::GetsHexOrEnchantment),
        "you use an adrenal skill" => (1, When::Uses(Which::Adrenal)),
        "you use an attack skill" => (1, When::Uses(Which::Kind(SkillKind::Attack))),
        "you cast another enchantment" => (1, When::Uses(Which::Kind(SkillKind::Enchantment))),
        "your Health drops below 50%"
        | "damage drops your health below 50%"
        | "damage drops your Health below 50%" => (1, When::BelowHalf),
        "the foe takes damage" | "that foe takes damage" => (1, When::Hurt),
        "damage drops your Health below 25% of maximum" => (1, When::BelowQuarter),
        "you next fail to hit" => (1, When::Fails),
        "it prevents a knock down" => (1, When::KeepsUp),
        "that member hits with an attack skill" => (1, When::HitsWithSkill),
        "you use a non-hex skill" => (1, When::Uses(Which::NotKind(SkillKind::Hex))),
        "the ally attacks or uses a skill"
        | "you hit or use a skill"
        | "you hit with an attack or use a skill" => (1, When::Acts),
        "foe's Energy drops to 0" | "foe's energy drops to 0" => (1, When::Drained),
        "you use a skill"
        | "target foe uses a skill"
        | "target uses a skill"
        | "that ally uses a skill"
        | "target uses a skill; then no damage"
        | "an ally successfully uses a skill" => (1, When::UsesSkill),
        _ => return None,
    })
}

pub fn immune(of: &str) -> Option<Immune> {
    Some(match of {
        "knock down" => Immune::KnockDown,
        "interrupts" => Immune::Interrupt,
        "conditions" => Immune::Conditions,
        "critical hits" | "extra critical hit damage" => Immune::Critical,
        "damage" => Immune::Damage,
        "hexes" | "next hex" => Immune::Hexes,
        name => Immune::Condition(condition(name)?),
    })
}

/// `None` for what is no condition.
pub fn condition(name: &str) -> Option<Condition> {
    Some(match name {
        "Bleeding" => Condition::Bleeding,
        "Blind" => Condition::Blind,
        "Burning" => Condition::Burning,
        "Cracked Armor" => Condition::CrackedArmor,
        "Crippled" => Condition::Crippled,
        "Dazed" => Condition::Dazed,
        "Deep Wound" => Condition::DeepWound,
        "Disease" => Condition::Disease,
        "Poison" => Condition::Poison,
        "Weakness" => Condition::Weakness,
        _ => return None,
    })
}
