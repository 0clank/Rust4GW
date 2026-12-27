//! Most of the time is saved by not looking at those to whom nothing can happen, and for that it is written down when something can.
//! These fights have a bit of everything in them, and nothing may be different when everybody is looked at in every step.
//!
//! After a change of what is written down, `FIGHTS` can be a thousand for once: with `--release` that takes a quarter of a minute.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const FIGHTS: u32 = 48;
/// How often everybody is looked at in a fight, each time after 100 ms.
const LOOKS: u32 = 400;

const CONDITIONS: [Condition; 10] = [
    Condition::Bleeding,
    Condition::Blind,
    Condition::Burning,
    Condition::CrackedArmor,
    Condition::Crippled,
    Condition::Dazed,
    Condition::DeepWound,
    Condition::Poison,
    Condition::Weakness,
    Condition::Disease,
];
const KINDS: [SkillKind; 16] = [
    SkillKind::Other,
    SkillKind::Spell,
    SkillKind::Spell,
    SkillKind::Hex,
    SkillKind::Hex,
    SkillKind::Enchantment,
    SkillKind::Enchantment,
    SkillKind::Weapon,
    SkillKind::Signet,
    SkillKind::Attack,
    SkillKind::Attack,
    SkillKind::Stance,
    SkillKind::Preparation,
    SkillKind::Shout,
    SkillKind::Ward,
    SkillKind::Ritual,
];

/// It also hurts, and the more the higher the rank is at the moment.
fn hurts_by_rank(skill: SimSkill, rank: u32) -> SimSkill {
    let hurts = Does::Damage(3 * rank, Some(DamageKind::Fire));
    let made = skill.clone().also(Deed::new(hurts, To::Target));
    made.at_ranks(move |now| Some(hurts_by_rank(skill.clone(), now("Fire Magic"))))
}

/// Numbers that look like chance, and are the same ones each time.
struct Chance(u32);

impl Chance {
    fn below(&mut self, end: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % end
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len() as u32) as usize]
    }

    fn seconds(&mut self, most: u32) -> Duration {
        ms(u64::from(250 * (1 + self.below(4 * most))))
    }

    fn holds(&mut self) -> While {
        let some = self.below(3) as usize;
        let part = 20 * (1 + self.below(4));
        let kind = self.one(&KINDS);
        let condition = self.one(&CONDITIONS);
        self.one(&[
            While::Enchanted(some),
            While::NotEnchanted,
            While::Hexed,
            While::Suffering,
            While::Has(kind),
            While::Attacking,
            While::UsingSkill,
            While::Spirits(some),
            While::Minions(some),
            While::Recharging(some),
            While::HealthBelow(part),
            While::HealthAbove(part),
            While::Moving,
            While::Standing,
            While::Overcast,
            While::Without(kind),
            While::HexedOrSuffering,
            While::Suffers(condition),
            While::NeitherHexedNorEnchanted,
            While::EnergyBelow(part / 4),
            While::Down,
            While::Hexes(some),
            While::HasKilled(some as u32),
        ])
    }

    fn when(&mut self) -> When {
        let every = 1 + self.below(4);
        self.one(&[
            When::Attacks,
            When::Hits,
            When::Struck,
            When::UsesSkill,
            When::Ends,
            When::Blocks,
            When::Fails,
            When::Kills,
            When::Hurt,
            When::KnockedDown,
            When::GetsCondition,
            When::EndsEarly,
            When::RunsOut,
            When::BelowHalf,
            When::EachSecond,
            When::Healed,
            When::Apart(300 * every),
            When::Untouched,
            When::Strikes,
            When::Moves,
            When::Every(every),
        ])
    }

    fn gives(&mut self) -> Gives {
        let part = 10 * (1 + self.below(9));
        let some = part as i32 / 10;
        let more = self.one(&[some, -some]);
        let kind = self.one(&KINDS);
        let which = self.one(&[Which::All, Which::Spells, Which::Kind(kind), Which::Adrenal]);
        let of = self.one(&[Attributes::All, Attributes::One("Fire Magic")]);
        self.one(&[
            Gives::HealthPips(more as f32),
            Gives::HealthPips(more as f32),
            Gives::EnergyPips(more as f32 / 3.0),
            Gives::MakerPips(more as f32 / 3.0),
            Gives::SlowerMove(part),
            Gives::FasterMove(part / 2),
            Gives::SlowerAttack(part),
            Gives::FasterAttack(part / 3),
            Gives::Armor(4 * more),
            Gives::ArmorStanding(5 * some),
            Gives::Block(part),
            Gives::Miss(part),
            Gives::LessDamage(part / 5),
            Gives::StrikeHarder(5 * some),
            Gives::Health(20 * more),
            Gives::HealthForEnchantments(part),
            Gives::HealthForEnergy(some as u32),
            Gives::Energy(more),
            Gives::DoubleUpkeep,
            Gives::PipsForSuffering {
                health: more as f32 / 2.0,
                energy: 1.0,
            },
            Gives::FasterCast(which, part / 2),
            Gives::SlowerCast(which, part),
            Gives::FasterRecharge(which, part / 2),
            Gives::Cannot(which),
            Gives::NoAttacks,
            Gives::Rooted,
            Gives::MoreRanks(of, some),
            Gives::SetRanks(of, some as u32),
            Gives::Survives(part),
            Gives::Limit(part / 5),
            Gives::TurnsToHealth(part),
            Gives::MoreAdrenaline(10 * more),
            Gives::Capitulates,
            Gives::Unseen,
            Gives::KnocksOut,
            Gives::InForm {
                armor: Some(8 * some),
                health: (more > 0).then_some(100 * some as u32),
            },
            Gives::FormEnergy {
                most: part,
                pips: Some(more as f32 / 3.0),
            },
            Gives::Immune(Immune::Conditions),
            Gives::BlockAround {
                percent: part,
                range: 300.0,
            },
        ])
    }

    fn stay(&mut self, deep: u32) -> Stay {
        let mut stay = Stay::new(self.seconds(12)).gives(self.gives());
        if self.below(3) == 0 {
            let when = self.holds();
            stay = stay.gives_while(when, self.gives());
        }
        if self.below(6) == 0 {
            stay = stay.only_while(self.holds());
        }
        if self.below(6) == 0 {
            let often = self.when();
            stay = stay.counted(1 + self.below(4), self.one(&[When::Moves, often]));
        }
        if self.below(8) == 0 {
            stay = stay.upkeep(1);
        }
        if self.below(12) == 0 {
            stay = stay.spreads();
        }
        if deep > 0 && self.below(2) == 0 {
            let when = self.when();
            stay = stay.on(when, self.deed(To::Holder, deep - 1));
        }
        stay
    }

    fn deed(&mut self, to: To, deep: u32) -> Deed {
        let points = 5 * (1 + self.below(20));
        let time = self.seconds(3);
        let kind = self.one(&KINDS);
        let which = self.one(&[Which::All, Which::Spells, Which::Kind(kind), Which::Adrenal]);
        let around = To::FoesAround {
            range: 250.0,
            with_target: true,
            most: None,
        };
        let what = match self.below(42) {
            0 | 1 => Does::Damage(points, Some(DamageKind::Fire)),
            2 => Does::StealHealth(points),
            3 => Does::LoseHealth(points),
            4 | 5 => Does::Heal(points),
            6 => Does::GainEnergy(points / 10),
            7 => Does::LoseEnergy(points / 10),
            8 => Does::Interrupt { only_spells: false },
            9 => Does::RemoveHex,
            10 => Does::RemoveEnchantment,
            11 => Does::RemoveConditions,
            12 => Does::KnockDown(time),
            13 => Does::GainAdrenaline(1 + points / 25),
            14 => Does::Overcast(points / 5),
            15 | 16 => {
                let condition = self.one(&CONDITIONS);
                Does::Leaves(Stay::condition(condition, self.seconds(10)))
            }
            17 => Does::PutToRest(100 * points),
            18 => Does::StepToTarget,
            19 => Does::SwapPlaces,
            20 => Does::StepAway(5.0 * points as f32),
            21 => Does::GiveConditions(2),
            22 => Does::TakeConditions(2),
            23 => Does::SpreadConditions(300.0),
            24 => Does::Disable(which, time),
            25 => Does::Recharge(which, points),
            26 => Does::HealMinions(points),
            27 => Does::Revive {
                health: Some(5 * points),
                energy: 10,
            },
            28 => Does::Sacrifice(points / 4),
            29 => Does::CallSpirits,
            30 => Does::LoseAdrenaline(1),
            31 => Does::RemoveKind(kind, 1),
            32 => Does::LosePart(points / 3),
            33 if deep > 0 => Does::Lay(vec![self.deed(around, deep - 1)]),
            34 if deep > 0 => Does::Later(time, vec![self.deed(to, deep - 1)]),
            35 | 36 if deep > 0 => Does::Place(Zone {
                range: 300.0,
                lasts: self.seconds(10),
                is_for: self.one(&[ZoneFor::Allies, ZoneFor::Foes, ZoneFor::All]),
                stay: self.stay(deep - 1),
            }),
            _ => Does::Leaves(self.stay(deep)),
        };
        let deed = Deed::new(what, to);
        match self.below(12) {
            0 => deed.only_if(OnlyIf::Own(self.holds())),
            1 => deed.only_if(OnlyIf::HolderIs(self.holds())),
            2 => {
                let against = [
                    Against::Casting,
                    Against::Attacking,
                    Against::Moving,
                    Against::HealthBelow(50),
                    Against::KnockedDown,
                    Against::NearEnemy(300.0),
                    Against::Alone(300.0),
                    Against::Summoned,
                ];
                deed.against([self.one(&against)])
            }
            3 => {
                let of = [
                    Per::ConditionOn,
                    Per::EnchantmentOn,
                    Per::SpiritNear,
                    Per::FoeAround(300),
                    Per::OwnSummoned,
                    Per::OwnOvercast,
                    Per::DeadFoe,
                ];
                deed.for_each(Each::Points(20), self.one(&of), Some(5))
            }
            4 => deed.chance(50),
            _ => deed,
        }
    }

    /// Somebody has other skills for some time.
    fn changes_skills(&mut self, id: u32, to: To) -> Vec<Deed> {
        let skills = vec![self.skill(1_000 + id, 0), self.skill(2_000 + id, 0)];
        let lasts = self.seconds(12);
        let form = Gives::InForm {
            armor: Some(40),
            health: self.one(&[None, Some(600)]),
        };
        let takes_form = Does::TakeForm {
            skills: skills.clone(),
            loses_effects: self.below(2) == 0,
            fists: None,
        };
        match self.below(4) {
            0 => vec![Deed::new(Does::Becomes { skills, lasts }, To::Own)],
            1 => vec![Deed::new(Does::StealSpell(lasts), to)],
            _ => [takes_form, Does::Leaves(Stay::new(lasts).gives(form))]
                .map(|what| Deed::new(what, To::Own))
                .into(),
        }
    }

    fn skill(&mut self, id: u32, deep: u32) -> SimSkill {
        let kind = self.one(&KINDS);
        let around = To::FoesAround {
            range: 250.0,
            with_target: true,
            most: None,
        };
        let (aim, to) = match kind {
            SkillKind::Hex | SkillKind::Attack => (Aim::Foe, self.one(&[To::Target, around])),
            SkillKind::Enchantment | SkillKind::Weapon => (Aim::Ally, To::Target),
            SkillKind::Stance | SkillKind::Preparation => (Aim::Own, To::Own),
            SkillKind::Shout => (Aim::Own, self.one(&[To::Own, To::Party(1_000.0)])),
            SkillKind::Ward | SkillKind::Ritual => (Aim::Own, To::Own),
            SkillKind::Signet => self.one(&[
                (Aim::DeadAlly, To::Target),
                (Aim::Spirit, To::Target),
                (Aim::Own, To::Minions(1_000.0)),
                (Aim::Own, To::AlliesAround(300.0)),
            ]),
            _ => self.one(&[
                (Aim::Foe, To::Target),
                (Aim::Foe, around),
                (Aim::Ally, To::Target),
            ]),
        };
        let mut deeds: Vec<_> = (0..=self.below(2)).map(|_| self.deed(to, deep)).collect();
        if kind == SkillKind::Ritual {
            let spirit = Spirit::new(8 + self.below(10), self.seconds(30));
            let spirit = match self.below(6) {
                0 => spirit.heals_party(10),
                4 => spirit.hurts_foes(10),
                1 => spirit.heals_ally(30, ms(1_500)),
                2 => spirit.guards(Guard::Block {
                    percent: 50,
                    costs: 10,
                }),
                3 => spirit.zone(ZoneFor::Allies, self.stay(deep)),
                _ => spirit.attacks(Does::Damage(20, Some(DamageKind::Lightning))),
            };
            let minion = Minion::new(self.fighter(), 200 + self.below(200), 144.0);
            let comes = match self.below(4) {
                0 => Does::Spawn(minion),
                _ => Does::Summon(spirit),
            };
            deeds = vec![Deed::new(comes, To::Own)];
        }
        if deep > 0 && self.below(8) == 0 {
            deeds.extend(self.changes_skills(id, to));
        }
        let is_quick = matches!(kind, SkillKind::Stance | SkillKind::Shout);
        let activation = if is_quick { ms(0) } else { self.seconds(2) };
        let skill = SimSkill::new(id, Effect::Nothing)
            .range(1_000.0)
            .activation(activation)
            .recharge(self.seconds(12))
            .of("Fire Magic")
            .does(kind, aim, deeds);
        let skill = match (to, self.below(2)) {
            (To::Target, 0) if aim == Aim::Foe => hurts_by_rank(skill, 8),
            _ => skill,
        };
        let skill = match kind {
            SkillKind::Attack => skill.combo(self.below(4) as u8, 0),
            _ => skill,
        };
        match self.below(4) {
            0 => skill.energy(0).adrenaline(4 + self.below(4)),
            _ => skill.energy(self.below(12)),
        }
    }

    fn fighter(&mut self) -> Fighter {
        let time = ms(self.one(&[1_330, 1_750, 2_400]));
        let mut fighter = Fighter::new(20)
            .weapon((10, 25), DamageKind::Slashing, time)
            .armor(60)
            .rank("Fire Magic", self.below(16))
            .energy_pips(self.below(5) as f32 - 1.0);
        if self.below(4) == 0 {
            let (health, energy) = self.one(&[(40, 0), (0, 5), (40, 5)]);
            fighter = fighter.more_at_most(self.holds(), health, energy);
        }
        if self.below(6) == 0 {
            fighter = fighter.health_pips(self.one(&[-1.0, 2.0]));
        }
        if self.below(4) == 0 {
            fighter = fighter.needs_rest();
        }
        if self.below(6) == 0 {
            fighter = fighter.explodes(60, 250.0);
        }
        if self.below(3) == 0 {
            let unmet = self.one(&[
                Unmet::WeakerWeapon(3),
                Unmet::LessArmor(8),
                Unmet::LessEnergy {
                    points: 6,
                    is_counted: false,
                },
            ]);
            fighter = fighter.needs("Fire Magic", self.below(16), unmet);
        }
        fighter
    }

    fn character(&mut self, skills: std::ops::Range<u32>) -> Character {
        let character = Character::new()
            .health(900)
            .energy(self.one(&[25, 60]))
            .reach(self.one(&[144.0, 1_000.0]))
            .fighter(match self.below(4) {
                0 => {
                    let own = self.fighter().beast_mastery(self.below(16));
                    let own = own.slow_attack(self.below(4), SkillId(511), ms(4_000));
                    let pet = Minion::new(own, 300, 144.0);
                    self.fighter().pet(pet.as_pet(ms(8_000)))
                }
                _ => self.fighter(),
            });
        skills.fold(character, |all, id| all.skill(self.skill(id, 2)))
    }

    fn foe(&mut self, number: u32) -> Foe {
        let group = number / 3;
        let at = Position::new(
            1_100.0 + 2_400.0 * group as f32 + self.below(300) as f32,
            self.below(1_000) as f32,
        );
        let mut foe = Foe::at(at.x, at.y)
            .health(300 + self.below(400))
            .reach(self.one(&[144.0, 1_000.0]))
            .in_group(group)
            .fighter(self.fighter());
        if self.below(3) == 0 {
            foe = foe.patrols(150.0, [Position::new(at.x - 1_100.0, at.y), at]);
        }
        foe = match self.below(12) {
            0 => foe.hides(),
            1 => foe.wave(1),
            2 => foe.flees_below(0.3),
            3 => foe.no_corpse(),
            4 => foe.enchanted(),
            5 => foe.boss(),
            6 => foe.moves(Moves::Never),
            _ => foe,
        };
        let first = 100 + 10 * number;
        (first..first + 4).fold(foe, |foe, id| foe.skill(self.skill(id, 2)))
    }

    /// A field with some walls in it.
    fn ground(&mut self) -> Ground {
        let square = |column| match column > 2 && self.below(9) == 0 {
            true => '.',
            false => '#',
        };
        let squares: Vec<_> = (0..40).cycle().take(5 * 40).map(square).collect();
        let lines: Vec<String> = squares.chunks(40).map(|it| it.iter().collect()).collect();
        Ground::drawn(&lines.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// What the player does next.
    fn command(&mut self, foes: &[Agent]) -> Command {
        let foe = foes.first().map(|foe| foe.id);
        let go = Command::Move(Position::new(
            self.below(7_500) as f32,
            self.below(1_000) as f32,
        ));
        let hero = HeroIndex::new(1 + self.below(3) as u8).unwrap();
        match (self.below(10), foe) {
            (9, _) => Command::ChangeWeaponSet(WeaponSet::new(1 + self.below(2) as u8).unwrap()),
            (6, _) => Command::CancelAction,
            (7, _) => Command::FlagHero {
                hero,
                at: self.one(&[None, Some(Position::new(1_500.0, 300.0))]),
            },
            (8, foe) => Command::UseHeroSkill {
                hero,
                slot: SkillSlot::new(1 + self.below(4) as u8).unwrap(),
                target: foe,
            },
            (0, _) | (_, None) => go,
            (1, Some(foe)) => Command::CallTarget(foe),
            (2 | 3, Some(foe)) => Command::Attack(foe),
            _ => Command::UseSkill {
                slot: SkillSlot::new(1 + self.below(4) as u8).unwrap(),
                target: foe,
            },
        }
    }
}

/// Everybody at one time, and the arrows of health and energy that they have.
type Look = (Vec<Agent>, Vec<(f32, f32)>);

/// What everybody lost to arrows and got from them, by who had left what did it.
type Arrows = [Vec<ByArrows>; 3];

/// Everything that anybody sees of a fight, and what happens in it.
fn fight(number: u32, leaves_nobody_out: bool) -> (Vec<Look>, Vec<Entry>, Arrows) {
    let mut chance = Chance(number.wrapping_mul(2_654_435_761));
    let field = Map::explorable(MapId(1), Position::new(300.0, 500.0));
    let field = match number % 4 {
        0 => field,
        _ => field.ground(chance.ground()),
    };
    let map = (0..9).fold(field, |map, number| map.foe(chance.foe(number)));
    let player = chance.character(1..5);
    let scenario = Scenario::new(map).player(player.weapon_set(chance.character(1..5)));
    let heroes = (1..4).map(|hero| (HeroId(hero), chance.character(10 * hero..10 * hero + 5)));
    let heroes: Vec<_> = heroes.collect();
    let scenario = heroes
        .into_iter()
        .fold(scenario, |all, (id, hero)| all.hero(id, hero));
    let sim = scenario.seed(number.into()).start();
    if leaves_nobody_out {
        sim.world(|world| world.leave_nobody_out());
    }
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let looks = (0..LOOKS).map(|look| {
        if look % 15 == 0 {
            let foes = sim.world(|world| world.foes());
            let _ = session.send(chance.command(&foes));
        }
        session.sleep(ms(100)).unwrap();
        let agents = session.agents().unwrap();
        let arrows = sim.world(|world| {
            let all = world.fighting().into_iter();
            let arrows = all.filter_map(|(_, _, agent, _)| world.arrows(agent.id));
            arrows.map(|(health, energy, _)| (health, energy)).collect()
        });
        (agents, arrows)
    });
    let looks = looks.collect();
    let by_arrows = sim.world(|world| {
        [
            world.lost_to_arrows().collect(),
            world.healed_by_arrows().collect(),
            world.energised_by_arrows().collect(),
        ]
    });
    (looks, sim.log(), by_arrows)
}

#[test]
fn nothing_is_different_when_nobody_is_left_out() {
    let threads = std::thread::available_parallelism().map_or(1, usize::from) as u32;
    let of_one = |thread: u32| {
        for number in (thread..FIGHTS).step_by(threads as usize) {
            let (fast, slow) = (fight(number, false), fight(number, true));
            let other = std::iter::zip(&fast.1, &slow.1).find(|(fast, slow)| fast != slow);
            assert_eq!(other, None, "fight {number}");
            let other = std::iter::zip(&fast.0, &slow.0).position(|(fast, slow)| fast != slow);
            assert_eq!(other, None, "fight {number}: the look at which it differs");
            assert_eq!(fast.1.len(), slow.1.len(), "fight {number}");
            assert_eq!(fast.2, slow.2, "fight {number}");
        }
    };
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..threads)
            .map(|thread| scope.spawn(move || of_one(thread)))
            .collect();
        for one in all {
            one.join().unwrap();
        }
    });
}
