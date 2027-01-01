//! Skills that exist in one mission, quest or place only, such as those of a mount. Each is read as a whole, because what it does
//! is mostly said in words that no other skill has.

use std::time::Duration;

use gw_core::{SkillId, range};
use gw_sim::fight::{
    Against, Attributes, Condition, DamageKind, Deed, Does, Each, Gives, Immune, OnlyIf, Per,
    SkillKind, Stay, To, When, Which, While, Zone, ZoneFor,
};
use gw_sim::{SimSkill, skills};

use super::effects::{FORM, Reader};
use super::last_effects::{foes_around, foes_near};

const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const AREA: f32 = range::exact::AREA;
const EARSHOT: f32 = range::exact::EARSHOT;
/// Everywhere on the map.
const EVERYWHERE: f32 = f32::MAX;

/// Longer than anybody plays, for what a mission or a mount does the whole time.
pub const FOR_GOOD: Duration = Duration::from_secs(1_000_000);

const JUNUNDU_FEAST: &str = "Junundu Feast";
/// https://wiki.guildwars.com/wiki/Junundu_Feast: "actually lasts 2 minutes", as the numbers of the game say
const FEAST_LASTS: Duration = Duration::from_secs(120);
/// The ground with lava. https://wiki.guildwars.com/wiki/Lava_Pool
const LAVA: [u32; 2] = [2025, 2346];
const LAVA_HURTS: Duration = Duration::from_secs(3);
const KNOCKS_DOWN: Duration = Duration::from_secs(2);
/// The game itself knows only that it burns. A guess, the time of lava.
const KEG_BURNS: Duration = LAVA_HURTS;
/// https://wiki.guildwars.com/wiki/Janthir's_Gaze does not say how far. This is the number of the game.
const GAZE: f32 = 450.0;
/// Of the points until Dhuum rests: the number of the game for one use.
const FOR_REST: u32 = 20;
/// https://wiki.guildwars.com/wiki/STAND_UP!: "no more than 15 energy per second by using this skill". So a guess: a point each time.
const FOR_STANDING_UP: u32 = 1;
/// How many foes fill the rage bar. A guess: the wiki only says that they do.
const FILLS_RAGE: u32 = 10;
/// How often a new storm comes. The game has a 5 there, which is taken for seconds.
const STORM: u32 = 5;
/// The absorbed damage for an urn of level 1, with which it is found. https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor
const URN: u32 = 80;
/// Percent of the own health. https://wiki.guildwars.com/wiki/Sugar_Infusion
const INFUSED: u32 = 25;
/// Damage of the light, and how close: the numbers of the game.
const LIGHT: (u32, f32) = (300, 156.0);

impl Reader<'_> {
    /// The points of an effect of the skill, counted from 0, or 0 if it says none.
    fn points_of(&self, effect: usize) -> u32 {
        let effect = self.skill.does.get(effect);
        effect.and_then(|it| self.points(it)).unwrap_or(0)
    }

    fn time_of_effect(&self, effect: usize) -> Duration {
        let effect = self.skill.does.get(effect);
        effect.and_then(|it| self.lasts(it)).unwrap_or(FOR_GOOD)
    }

    /// Reads everything that the skill does if it is one of these.
    pub fn alone(&mut self) -> Option<()> {
        let name = self.skill.name.trim_matches('"').to_owned();
        self.of_wurms(&name)
            .or_else(|| self.of_other_forms(&name))
            .or_else(|| self.of_disguises(&name))
            .or_else(|| self.of_quests(&name))
            .or_else(|| self.of_campaigns(&name))
            .or_else(|| self.of_places(&name))
            .or_else(|| self.of_flux(&name))
            .or_else(|| self.of_bosses(&name))
    }

    /// Mounts. What they have instead of the own skills is in [`super::mission_skills::FORMS`].
    fn of_wurms(&mut self, name: &str) -> Option<()> {
        let points = self.points_of(0);
        match name {
            // https://wiki.guildwars.com/wiki/Desert_Wurm_(disguise)
            "Desert Wurm" => {
                self.takes_form(None, Some(3_000), Some((60, None)));
                for gives in [
                    Gives::StrikesAsMount,
                    Gives::ArmorAgainstElements(-22),
                    Gives::Immune(Immune::KnockDown),
                    Gives::Immune(Immune::DeadlyGround),
                ] {
                    self.gives_to(To::Own, FOR_GOOD, gives);
                }
            }
            // https://wiki.guildwars.com/wiki/Devourer_skill. When it dies, its rider goes on without it
            "Siege Devourer" => {
                self.takes_form(None, Some(1_000), Some((25, None)));
                self.gives_to(To::Own, FOR_GOOD, Gives::StrikesAsMount);
                self.gives_to(To::Own, FOR_GOOD, Gives::Survives(1_000));
            }
            "Leave Junundu" | "Dismount Siege Devourer" => {
                self.does_now(Does::LeaveForm, To::Own);
            }
            // See [`feast`]
            JUNUNDU_FEAST => {}
            "Burning Breath" => {
                let burns = Stay::condition(Condition::Burning, self.time_of_effect(1));
                self.does_now(Does::Damage(points, Some(DamageKind::Fire)), To::Target);
                self.does_now(Does::Leaves(burns), To::Target);
            }
            "Junundu Siege" => {
                self.does_now(Does::Damage(points, Some(DamageKind::Earth)), To::Target);
                self.does_now(Does::KnockDown(KNOCKS_DOWN), To::Target);
            }
            // https://wiki.guildwars.com/wiki/Junundu_Wail: "Junundu are resurrected at full health and energy"
            "Junundu Wail" => {
                let back = Does::Revive {
                    health: Some(100),
                    energy: 100,
                };
                self.does_now(back, To::Dead(EARSHOT));
                let heals = Deed::new(Does::Heal(0), To::Own)
                    .only_if(OnlyIf::NoFoeNear(EARSHOT as u32))
                    .for_each(Each::Points(self.points_of(1)), Per::AllyNear, None);
                self.deeds.push(heals);
            }
            // It cannot be used, see [`limits`]
            "Unknown Junundu Ability" => {}
            "Siege Devourer Feast" => {
                self.does_now(Does::Heal(points), To::Own);
            }
            // https://wiki.guildwars.com/wiki/HYAHHHHH!: a faster one becomes the next slower one when its time is over
            "HYAHHHHH!" => {
                let mut stays: Vec<Stay> = Vec::new();
                for times in 1..=3 {
                    let faster = Stay::new(self.time_of_effect(0))
                        .gives(Gives::FasterMove(points * times))
                        .counted(1, When::Uses(Which::AllButThis))
                        .only_while(While::Moving);
                    let slower = stays.last().map(|it| Does::Leaves(it.clone()));
                    let faster = match slower {
                        Some(slower) => faster.on(When::RunsOut, Deed::new(slower, To::Holder)),
                        None => faster,
                    };
                    stays.push(faster);
                }
                self.does_now(Does::LeavesNext(stays), To::Own);
            }
            _ => return None,
        }
        Some(())
    }

    fn takes_form(
        &mut self,
        armor: Option<i32>,
        health: Option<u32>,
        energy: Option<(u32, Option<f32>)>,
    ) {
        let form = Gives::InForm { armor, health };
        self.gives_to(To::Own, FOR_GOOD, form);
        if let Some((most, pips)) = energy {
            self.gives_to(To::Own, FOR_GOOD, Gives::FormEnergy { most, pips });
        }
    }

    /// Disguises that bring their own skills. The database does not have them, see [`super::mission_skills::DISGUISES`].
    fn of_disguises(&mut self, name: &str) -> Option<()> {
        // An enchantment has the name of one of them
        if self.skill.skill_type != FORM {
            return None;
        }
        let no_ranks = Gives::SetRanks(Attributes::All, 0);
        match name {
            // https://wiki.guildwars.com/wiki/G.O.L.E.M._(disguise)
            "G.O.L.E.M." => self.takes_form(Some(70), Some(1_024), Some((64, Some(4.0)))),
            // https://wiki.guildwars.com/wiki/Going_Commando
            "Going Commando" => self.takes_form(Some(80), Some(600), Some((40, Some(4.0)))),
            // https://wiki.guildwars.com/wiki/Dwarven_Boxing, in hard mode
            "Brawling" => {
                self.takes_form(None, Some(600), Some((15, Some(0.0))));
                self.gives_to(To::Own, FOR_GOOD, Gives::KnocksOut);
                let heals = Deed::new(Does::Heal(300), To::Own);
                self.does_when(To::Own, FOR_GOOD, When::Kills, heals);
            }
            // https://wiki.guildwars.com/wiki/Agent_of_the_Mad_King: "All attribute ranks are set to zero"
            "Agent of the Mad King" => {
                self.takes_form(None, None, None);
                self.gives_to(To::Own, FOR_GOOD, no_ranks);
            }
            // https://wiki.guildwars.com/wiki/Candy_Corn_Infantry: "characters cannot auto attack"
            "Candy Corn Infantry" => {
                self.takes_form(None, None, None);
                self.gives_to(To::Own, FOR_GOOD, Gives::NoAttacks);
            }
            // https://wiki.guildwars.com/wiki/Keiran_Thackeray_(disguise)
            "Keiran Thackeray" => {
                self.takes_form(Some(70), None, None);
                for gives in [
                    Gives::ArmorAgainstElements(50),
                    Gives::SetRanks(
                        Attributes::These(&["Expertise", "Marksmanship", "Wilderness Survival"]),
                        20,
                    ),
                ] {
                    self.gives_to(To::Own, FOR_GOOD, gives);
                }
            }
            // https://wiki.guildwars.com/wiki/The_Nightman_Cometh: it goes on beside the fight, so nobody attacks it
            "Spirit Form" => {
                self.takes_form(None, None, None);
                self.gives_to(To::Own, FOR_GOOD, Gives::Unseen);
            }
            _ => return None,
        }
        Some(())
    }

    /// Skills of these disguises.
    fn of_other_forms(&mut self, name: &str) -> Option<()> {
        let points = self.points_of(0);
        let lasts = self.time_of_effect(0);
        let foe = |name| Against::Creature(name);
        match name {
            "I'll Be Back!" => {
                self.gives_to(To::Own, lasts, Gives::Survives(self.points_of(1)));
            }
            "Tango Down!" => {
                self.does_now(Does::RemoveHex, To::Own);
                self.does_now(Does::RemoveCondition(1, None), To::Own);
                let stay = Stay::new(self.time_of_effect(2))
                    .gives(Gives::HealthPips(self.points_of(2) as f32))
                    .gives(Gives::EnergyPips(self.points_of(3) as f32))
                    .gives(Gives::FasterAttack(self.points_of(4)));
                let deed = Deed::new(Does::LeavesFor(stay), To::Own).for_each(
                    Each::Points(1),
                    Per::DeadFoe,
                    None,
                );
                self.deeds.push(deed);
            }
            "Annihilator Beam" => {
                for to in [To::Target, To::FoesBetween] {
                    self.does_now(Does::Damage(points, None), to);
                }
            }
            "Annihilator Strike" => {
                self.does_now(Does::StealHealth(points), To::Target);
                let more = Does::StealHealth(self.points_of(1));
                self.deeds
                    .push(Deed::new(more, To::Target).against([foe("Sarah")]));
            }
            "Annihilator Toss" => {
                self.does_now(Does::ThrowInto(&LAVA), To::Target);
            }
            // Golems have others with this name
            "Phase Shield" if self.skill.does.first()?.lasts.is_some() => {
                let shield = Stay::new(lasts).gives(Gives::Absorbs(250));
                for to in [To::Own, To::AlliesAround(NEARBY)] {
                    self.does_now(Does::Leaves(shield.clone()), to);
                    self.does_now(Does::RemoveNamed("Spectral Agony"), to);
                }
            }
            "Fragmentation Grenade" => {
                let rings = [(0.0, ADJACENT), (ADJACENT, NEARBY), (NEARBY, AREA)];
                for (place, (from, to)) in rings.into_iter().enumerate() {
                    let ring = To::FoesInRing { from, to };
                    let points = self.points_of(2 * place);
                    let bleeds = self.time_of_effect(2 * place + 1);
                    let bleeds = Stay::condition(Condition::Bleeding, bleeds);
                    self.does_now(Does::Damage(points, Some(DamageKind::Physical)), ring);
                    self.does_now(Does::Leaves(bleeds), ring);
                }
            }
            "Tear Gas" => {
                let fire = Does::Damage(points, Some(DamageKind::Fire));
                self.does_now(fire, foes_around(ADJACENT, true));
                let poison = Stay::condition(Condition::Poison, self.time_of_effect(1));
                let poison = Deed::new(Does::Leaves(poison), To::Holder);
                let screen = self.time_of_effect(2);
                let stay = Stay::new(screen)
                    .gives(Gives::Cannot(Which::Spells))
                    .on(When::EachSecond, poison);
                self.place(ADJACENT, ZoneFor::Foes, stay, To::Target);
            }
            // https://wiki.guildwars.com/wiki/STAND_UP!
            "STAND UP!" => {
                self.does_now(Does::StandUp(FOR_STANDING_UP), To::Own);
            }
            "Brawling Block" => {
                let is_dazed = OnlyIf::OwnNot(While::Suffers(Condition::Dazed));
                let blocks = Stay::new(lasts)
                    .gives(Gives::Block(points))
                    .counted(1, When::Blocks)
                    .on(
                        When::Uses(Which::Kind(SkillKind::Attack)),
                        Deed::new(Does::EndThis, To::Holder),
                    );
                self.does_now_if(Does::Leaves(blocks), To::Own, is_dazed);
            }
            "Sugar Infusion" => {
                let points = INFUSED;
                self.does_now(Does::LosePart(points), To::Own);
                // What was lost is this part of what is left
                let part = |percent: u32| Each::Percent(points * percent / (100 - points.min(99)));
                let deed = Deed::new(Does::Heal(0), To::Target);
                let usual = deed.clone().for_each(part(150), Per::OwnHealth, None);
                let king = deed.for_each(part(200), Per::OwnHealth, None);
                self.deeds
                    .push(usual.against([Against::NoCreature("Mad King Thorn")]));
                self.deeds.push(king.against([foe("Mad King Thorn")]));
            }
            "The Mad King's Influence" => {
                let stay = Stay::new(lasts).gives(Gives::Capitulates);
                self.does_now(Does::Leaves(stay), foes_near(range::exact::SPIRIT));
            }
            "Dhuum's Rest" => {
                let rests = Deed::new(Does::PutToRest(FOR_REST), foes_near(EVERYWHERE));
                self.deeds.push(rests.against([foe("Dhuum")]));
                // That of a Reaper is on its own
                if self.skill.does.len() > 1 {
                    let time = self.time_of_effect(1);
                    self.does_now(Does::Disable(Which::Named("Ghostly Fury"), time), To::Own);
                }
            }
            "Ghostly Fury" => {
                self.does_now(Does::Damage(points, None), To::Target);
                let time = self.time_of_effect(1);
                self.does_now(Does::Disable(Which::Named("Dhuum's Rest"), time), To::Own);
            }
            "Encase Skeletal" => {
                let harmless = Stay::new(lasts)
                    .gives(Gives::NoAttacks)
                    .gives(Gives::Cannot(Which::All));
                let deed = Deed::new(Does::Leaves(harmless), To::Target);
                self.deeds.push(deed.against([foe("Skeleton of Dhuum")]));
            }
            "Touch of Dhuum" => {
                self.does_now(Does::StealHealth(points), To::Target);
                self.does_now_if(Does::Destroy, To::Target, OnlyIf::WorstMorale);
                self.does_now(Does::ChangeMorale(-15), To::Target);
            }
            "Reversal of Death" => {
                self.does_now(Does::ChangeMorale(5), To::Target);
            }
            _ => return None,
        }
        Some(())
    }

    fn place(&mut self, range: f32, is_for: ZoneFor, stay: Stay, at: To) {
        let zone = Zone {
            range,
            lasts: stay.lasts(),
            is_for,
            stay,
        };
        self.does_now(Does::Place(zone), at);
    }

    /// The Bonus Mission Pack and quests.
    fn of_quests(&mut self, name: &str) -> Option<()> {
        let points = self.points_of(0);
        let lasts = self.time_of_effect(0);
        match name {
            "Form Up and Advance!" => {
                let those = To::Companions(EARSHOT);
                self.does_now(Does::FallBack, those);
                let heals = Deed::new(Does::Heal(self.points_of(2)), To::Holder)
                    .only_if(OnlyIf::HolderIs(While::Moving));
                let stay = Stay::new(self.time_of_effect(1))
                    .gives(Gives::FasterMove(self.points_of(1)))
                    .on(When::EachSecond, heals);
                self.does_now(Does::Leaves(stay), those);
            }
            "Banner of the Unseen" => {
                let heals = Deed::new(Does::Heal(points), To::Holder);
                let ward = Stay::new(lasts).on(When::EachSecond, heals);
                self.place(AREA, ZoneFor::Allies, ward, To::Own);
                let last = Deed::new(Does::Heal(self.points_of(1)), To::AlliesAround(AREA));
                let own = Deed::new(Does::Heal(self.points_of(1)), To::Own)
                    .against([Against::Within(AREA)]);
                self.does_now(Does::Later(lasts, vec![last, own]), To::Own);
            }
            "Feign Death" => {
                let stay = Stay::new(FOR_GOOD)
                    .gives(Gives::Unseen)
                    .only_while(While::Standing);
                self.does_now(Does::Leaves(stay), To::Own);
            }
            "Hide" => {
                let stay = Stay::new(lasts)
                    .gives(Gives::Unseen)
                    .counted(1, When::Attacks);
                self.does_now(Does::Leaves(stay), To::Own);
            }
            "Dragon Empire Rage" => {
                self.does_now(Does::Damage(points, None), foes_near(NEARBY));
                let more = Gives::Health(self.points_of(1) as i32);
                self.gives_to(To::Own, self.time_of_effect(1), more);
            }
            // The one with that name in the numbers of the game is used on oneself
            "Rurik Must Live" => {
                self.gives_to(To::Own, lasts, Gives::CannotDie);
            }
            "Hidden Rock" => {
                let dazed = Stay::condition(Condition::Dazed, self.time_of_effect(1));
                let stay = Stay::new(FOR_GOOD)
                    .on(
                        When::Deals,
                        Deed::new(Does::KnockDown(KNOCKS_DOWN), To::Target),
                    )
                    .on(When::Deals, Deed::new(Does::Leaves(dazed), To::Target))
                    .counted(1, When::Deals);
                self.does_now(Does::Leaves(stay), To::Own);
            }
            "Snow Down the Shirt" => {
                let stops = Does::Interrupt { only_spells: false };
                let stops = Deed::new(stops, To::Holder);
                self.does_when(To::Target, lasts, When::Hurt, stops);
            }
            "Volfen Bloodlust" => {
                let is_of_quest = self.other("other").is_some();
                let (lasts, range) = match is_of_quest {
                    true => (lasts, ADJACENT),
                    false => (self.by_norn_rank()?, NEARBY),
                };
                let stay = Stay::new(lasts).gives(Gives::FasterAttack(points));
                self.does_now(Does::Leaves(stay), To::Party(range));
            }
            _ => return None,
        }
        Some(())
    }

    /// https://wiki.guildwars.com/wiki/Volfen_Bloodlust: from 2 seconds without a rank to 7 from rank 5 on.
    fn by_norn_rank(&self) -> Option<Duration> {
        let (first, last) = skills::numbers(SkillId(*self.skill.ids.first()?))?.duration;
        let rank = (self.rank_of)("Norn rank");
        Some(Duration::from_secs((first + rank).min(last).into()))
    }

    /// Skills and carried things of the missions of the campaigns.
    fn of_campaigns(&mut self, name: &str) -> Option<()> {
        let points = self.points_of(0);
        let lasts = self.time_of_effect(0);
        match name {
            "Disarm Trap" => {
                self.does_now(Does::RemoveTraps(EARSHOT), To::Own);
            }
            // https://wiki.guildwars.com/wiki/Vial_of_Purified_Water: the damage comes after it has become vulnerable
            "Vial of Purified Water" => {
                self.gives_to_now(To::Target, lasts, Gives::Vulnerable);
                self.does_now(Does::Damage(self.points_of(1), None), To::Target);
                self.does_now(Does::Interrupt { only_spells: true }, To::Target);
            }
            // https://wiki.guildwars.com/wiki/Light_of_Seborhin: it hurts them although nothing else does
            "Light of Seborhin" => {
                let (points, range) = LIGHT;
                self.does_now(Does::LoseHealth(points), foes_near(range));
            }
            "Shield of Saint Viktor" => {
                let shield = Does::ShareShield {
                    points: URN,
                    lasts: FOR_GOOD,
                };
                self.does_now(shield, To::Allies(AREA));
            }
            "Scepter of Orr's Aura" => {
                let stay = Stay::new(FOR_GOOD).gives(Gives::Energy(points as i32));
                self.place(ADJACENT, ZoneFor::Allies, stay, To::Own);
            }
            "Scepter of Orr's Power" => {
                let pips = Gives::EnergyPips(points as f32);
                self.gives_to(To::Own, FOR_GOOD, pips);
            }
            "Dwarven Powder Keg" => {
                let burns = Stay::condition(Condition::Burning, KEG_BURNS);
                self.does_now(Does::KnockDown(KNOCKS_DOWN), foes_near(NEARBY));
                self.does_now(Does::Leaves(burns), foes_near(NEARBY));
            }
            "Aura of the Staff of the Mists" => {
                let every = When::Every(4);
                let heals = Deed::new(Does::Heal(points), To::Party(AREA));
                let hurts = Deed::new(Does::LoseHealth(self.points_of(1)), foes_near(NEARBY));
                self.does_when(To::Own, FOR_GOOD, every, heals);
                self.does_when(To::Own, FOR_GOOD, every, hurts);
            }
            "Battle Cry" => {
                let stay = Stay::new(lasts)
                    .gives(Gives::FasterMove(points))
                    .gives(Gives::FasterAttack(self.points_of(1)))
                    .gives(Gives::FasterRecharge(Which::All, self.points_of(2)));
                self.does_now(Does::Leaves(stay), To::Party(EVERYWHERE));
            }
            "Janthir's Gaze" => {
                self.does_now(Does::KnockDown(KNOCKS_DOWN), foes_near(GAZE));
            }
            "Guardian Pacify" => {
                let stay = Stay::new(FOR_GOOD)
                    .gives(Gives::NoAttacks)
                    .gives(Gives::Cannot(Which::All))
                    .counted(1, When::Targeted);
                self.does_now(Does::Leaves(stay), To::Own);
            }
            "Teleport Players" => {
                self.does_now(Does::Come, foes_near(EVERYWHERE));
            }
            "Signet of Capture" => {
                self.does_now(Does::CaptureElite, To::Own);
            }
            _ => return None,
        }
        Some(())
    }

    /// What somebody has on at a place, as long as it is there.
    fn of_places(&mut self, name: &str) -> Option<()> {
        let points = self.points_of(0);
        let burns = Stay::condition(Condition::Burning, LAVA_HURTS);
        let mut gives = |gives| self.gives_to(To::Own, FOR_GOOD, gives);
        match name {
            "Domain of Energy Draining" => gives(Gives::EnergyPips(-(points as f32))),
            "Domain of Health Draining" => gives(Gives::HealthPips(-(points as f32))),
            "Domain of Slow" => gives(Gives::SlowerMove(points)),
            "Domain of Elements" => {
                let storm = Deed::new(Does::OneOf(storms()), To::Target);
                self.does_when(To::Own, FOR_GOOD, When::Every(STORM), storm);
            }
            "Eastern Health Shrine Bonus"
            | "Northern Health Shrine Bonus"
            | "Southern Health Shrine Bonus"
            | "Western Health Shrine Bonus" => gives(Gives::Health(points as i32)),
            "Burning Ground" => {
                self.does_now(Does::Leaves(burns), To::Own);
            }
            "Lava Pool" => {
                let cripples = Stay::condition(Condition::Crippled, LAVA_HURTS);
                self.does_now(Does::Leaves(burns), To::Own);
                self.does_now(Does::Leaves(cripples), To::Own);
            }
            "Freezing Ground" => {
                let near = foes_around(AREA, true);
                let slows = Stay::new(self.time_of_effect(1));
                let slows = slows.gives(Gives::SlowerMove(self.points_of(1)));
                let trap = vec![
                    Deed::new(Does::Damage(points, Some(DamageKind::Cold)), near),
                    Deed::new(Does::Leaves(slows), near),
                ];
                self.does_now(Does::Lay(trap), To::Own);
            }
            // https://wiki.guildwars.com/wiki/Desert_Wurm_(disguise): "Tunneling through Rocky Ground causes the player to leave"
            "Rocky Ground" => {
                let leaves = Deed::new(Does::LeaveForm, To::Own);
                let tunnel = When::Uses(Which::Named("Junundu Tunnel"));
                self.does_when(To::Own, FOR_GOOD, tunnel, leaves);
            }
            "Capture Point" => {
                let stay = Stay::new(FOR_GOOD).gives(Gives::OnOwnInitiative);
                self.place(EARSHOT, ZoneFor::Allies, stay, To::Own);
            }
            "Untouchable" => {
                let time = self.time_of_effect(0);
                for immune in [
                    Immune::Damage,
                    Immune::HealthLoss,
                    Immune::Conditions,
                    Immune::Hexes,
                ] {
                    self.gives_to(To::Own, time, Gives::Immune(immune));
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// What everybody has in PvP for a month.
    // https://wiki.guildwars.com/wiki/Flux
    fn of_flux(&mut self, name: &str) -> Option<()> {
        let points = self.points_of(0);
        let succor = self.time_of_effect(0);
        let mut when = |when, deed| self.does_when(To::Own, FOR_GOOD, when, deed);
        match name {
            "A Dying Curse" => {
                when(
                    When::Kills,
                    Deed::new(Does::Damage(points, None), foes_around(ADJACENT, false)),
                );
                let poison = Stay::condition(Condition::Poison, self.time_of_effect(1));
                let poison = Deed::new(Does::Leaves(poison), foes_around(ADJACENT, false));
                self.does_when(To::Own, FOR_GOOD, When::Kills, poison);
            }
            "Victorious Renewal" => {
                let heals = Does::HealPart {
                    percent: points,
                    less_for_each: 0,
                };
                when(When::Kills, Deed::new(heals, To::Own));
            }
            "Battle of Attrition" => {
                when(When::Every(60), Deed::new(Does::ChangeMorale(-2), To::Own));
            }
            "Fight Against Despair" => {
                when(When::Kills, Deed::new(Does::ChangeMorale(5), To::Own));
                let grieves = Deed::new(Does::ChangeMorale(-5), To::Others(EVERYWHERE));
                self.does_when(To::Own, FOR_GOOD, When::Dies, grieves);
            }
            "Death's Succor" => {
                let stay = Stay::new(succor);
                let stay = stay.gives(Gives::DealsPercent(points as i32));
                let helps = Deed::new(Does::Leaves(stay), To::Others(EARSHOT));
                when(When::Dies, helps);
            }
            "Fight or Flight" => {
                let faster = [
                    Gives::FasterAttack(points),
                    Gives::FasterMove(self.points_of(1)),
                ];
                let stay = Stay::new(FOR_GOOD);
                let stay = faster.into_iter().fold(stay, |stay, gives| {
                    stay.gives_while(While::HealthBelow(20), gives)
                });
                self.does_now(Does::Leaves(stay), To::Own);
            }
            // The database has the 110% that are left of 100%
            "Reckless Advance" => {
                let more = Gives::MoreDamage(points.saturating_sub(100));
                let stay = Stay::new(FOR_GOOD).gives_while(While::Moving, more);
                self.does_now(Does::Leaves(stay), To::Own);
            }
            "Renewing Escape" => {
                let heals = Does::HealPart {
                    percent: points,
                    less_for_each: 1,
                };
                let heals = Deed::new(heals, To::Own).only_if(OnlyIf::Own(While::Moving));
                when(When::EachSecond, heals);
            }
            "Rage of the Djinn" => {
                self.gives_to(To::Own, FOR_GOOD, Gives::ElementsPierce(10));
            }
            "Solidarity" => {
                let spares = Gives::SpareEachSecond {
                    points,
                    range: AREA as u32,
                };
                self.gives_to(To::Own, FOR_GOOD, spares);
            }
            "The Way of One" => {
                let more = Gives::HealedMoreAlone {
                    percent: 10,
                    less_for_each: 2,
                };
                self.gives_to(To::Own, FOR_GOOD, more);
            }
            _ => return None,
        }
        Some(())
    }

    /// Something that has to be there before what the skill does next.
    fn gives_to_now(&mut self, to: To, lasts: Duration, gives: Gives) {
        self.does_now(Does::Leaves(Stay::new(lasts).gives(gives)), to);
    }
}

/// One of the spells of the place: its damage each second to one who is there. Each has its own, so those of others do not count too.
// https://wiki.guildwars.com/wiki/Domain_of_Elements names them, and the database has their numbers. How long they last is that
// of the spells with the same names, and that of Lightning is one stroke
fn storms() -> Vec<Deed> {
    let storm = |seconds: u64, points, kind, stops| {
        let each = (0..seconds).map(move |second| {
            let mut deeds = vec![Deed::new(Does::Damage(points, Some(kind)), To::Target)];
            if stops {
                let stops = Does::Interrupt { only_spells: true };
                deeds.push(Deed::new(stops, To::Target));
            }
            Deed::new(Does::Later(Duration::from_secs(second), deeds), To::Target)
        });
        Deed::new(Does::All(each.collect()), To::Target)
    };
    let blinds = Stay::condition(Condition::Blind, Duration::from_secs(10));
    let blinds = Deed::new(Does::Leaves(blinds), To::Target);
    let mut eruption = storm(5, 35, DamageKind::Earth, false);
    if let Does::All(all) = &mut eruption.what {
        let end = Does::Later(Duration::from_secs(5), vec![blinds]);
        all.push(Deed::new(end, To::Target));
    }
    vec![
        storm(1, 55, DamageKind::Lightning, false),
        eruption,
        storm(10, 32, DamageKind::Fire, false),
        storm(10, 35, DamageKind::Cold, true),
    ]
}

/// What decides whether these can be used.
pub fn limits(name: &str, skill: SimSkill) -> SimSkill {
    match name.trim_matches('"') {
        "Burning Breath" | "Junundu Siege" => skill.not_nearer(NEARBY),
        "Unknown Junundu Ability" => skill.needs(While::Never),
        "Dragon Empire Rage" => skill.needs(While::HasKilled(FILLS_RAGE)),
        JUNUNDU_FEAST | "Siege Devourer Feast" => skill.needs_corpse(),
        "Dhuum's Rest" | "Disarm Trap" => skill.is_easy_to_interrupt(),
        _ => skill,
    }
}

/// It becomes one of these for a while.
pub fn feast(name: &str, skills: Vec<SimSkill>) -> Option<Deed> {
    let lasts = FEAST_LASTS;
    let is_feast = name == JUNUNDU_FEAST && !skills.is_empty();
    is_feast.then(|| Deed::new(Does::Becomes { skills, lasts }, To::Own))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use gw_record::world;

    use super::super::effects;

    /// Numbers of the wiki, by the name of the skill.
    #[test]
    fn skills_of_missions_do_what_the_wiki_says() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (name, parts) in [
            // A quarter of the own health goes, and the ally gets one and a half times that: half of what is left
            ("Sugar Infusion", vec!["LosePart(25)", "each: Percent(50)"]),
            (
                "Fragmentation Grenade",
                vec!["Damage(300,", "Damage(200,", "Damage(100,", "lasts: 15s"],
            ),
            (
                "Annihilator Strike",
                vec!["StealHealth(75)", "Creature(\"Sarah\")"],
            ),
            ("Siege Devourer Feast", vec!["GainHealth(200)"]),
            (
                "HYAHHHHH!",
                vec!["FasterMove(11)", "FasterMove(22)", "FasterMove(33)"],
            ),
            (
                "Junundu Wail",
                vec!["Revive {", "NoFoeNear(", "Points(500)"],
            ),
            ("Battle of Attrition", vec!["Every(60)", "ChangeMorale(-2)"]),
            ("Fight Against Despair", vec!["(Kills,", "(Dies,"]),
            ("Reckless Advance", vec!["(Moving, MoreDamage(10))"]),
            (
                "Fight or Flight",
                vec!["(HealthBelow(20), FasterAttack(20))"],
            ),
            ("Scepter of Orr's Aura", vec!["Energy(10)"]),
            ("Dragon Empire Rage", vec!["Damage(300,", "Health(200)"]),
            (
                "Domain of Elements",
                vec!["Every(5)", "Damage(55, Some(Lightning))"],
            ),
            (
                "Ghostly Fury",
                vec!["Damage(250,", "Named(\"Dhuum's Rest\")"],
            ),
            (
                "Touch of Dhuum",
                vec!["StealHealth(100)", "WorstMorale", "ChangeMorale(-15)"],
            ),
            ("Favorable Winds", vec!["ArrowsFaster(100)"]),
        ] {
            let known = world::skills_by_name(&home, name).unwrap().remove(0);
            let read =
                effects::read(super::super::id_of(&known).unwrap(), &known, |_| 0, 0.0).unwrap();
            let deeds = format!("{:?}", read.skill);
            for part in parts {
                assert!(deeds.contains(part), "{name}: {part} is not in {deeds}");
            }
            assert!(read.missing.is_empty(), "{name}: {:?}", read.missing);
        }
    }
}
