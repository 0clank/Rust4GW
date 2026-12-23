//! The farms of bots/farms, each on a made-up piece of its area. They show that the script does its steps in order and ends
//! well. They cannot show that the build survives, or that real foes come together as they should.

use super::*;

/// The outpost and the area of a farm, with the way there and back. Both exits are close to where the player arrives.
struct Area {
    outpost: (MapId, Position),
    /// Exit of the outpost.
    out: Position,
    area: (MapId, Position),
    /// Exit of the area.
    back: Position,
}

impl Area {
    fn scenario(&self, fill: impl FnOnce(Map) -> Map) -> Scenario {
        let (outpost, area) = (self.outpost.0, self.area.0);
        // After resigning, the party stands at the exit
        let arrive = at(self.out.x, self.out.y - 1_000.);
        let field = Map::explorable(area, self.area.1).exit(self.back, outpost, arrive);
        let town = Map::outpost(outpost, self.outpost.1).exit(self.out, area, self.area.1);
        Scenario::new(town).map(fill(field))
    }
}

fn bot(name: &str) -> PathBuf {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/farms");
    bots.join(name).with_extension("json")
}

fn is_dead(sim: &Sim) -> usize {
    let died = |entry: &Entry| matches!(entry.what, Happened::Died(_));
    sim.log().iter().filter(|entry| died(entry)).count()
}

/// The skills that the player and the heroes used, in order. Foes have none.
fn used(sim: &Sim) -> Vec<u32> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } => Some(skill.0),
        _ => None,
    });
    used.collect()
}

fn play_farm(name: &str, scenario: Scenario) -> Sim {
    let sim = scenario.start();
    let run = play_on(&bot(name), &sim);
    assert_eq!(run.result, Ok(()), "{:#?}", run.said);
    assert_eq!(run.messages(Level::Error), [""; 0]);
    sim
}

/// Dies and presses stop at many moments of the run, once each.
fn ends_well_whenever(name: &str, start: MapId, scenario: impl Fn() -> Scenario) {
    let sim = play_farm(name, scenario());
    let length = now(&sim);
    let mut deaths = 0;
    for part in 1..12 {
        let moment = length * part / 12;

        let control = Control::new();
        let button = control.clone();
        let sim = scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(name), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");

        let sim = scenario().at(moment, |world| world.kill_player()).start();
        let run = play_on(&bot(name), &sim);
        if let Err(error) = &run.result {
            deaths += 1;
            // On the way out it only does not arrive
            let text = error.to_string();
            let expected = text.contains("the player died") || text.contains("did not get");
            assert!(expected, "{moment:?}: {text}");
            let late = now(&sim) - moment;
            assert!(late < ms(60_000), "{late:?} after dying at {moment:?}");
        }
        assert_eq!(map_of(&sim), start);
    }
    // At some moments it is in the outpost, or the farm is already done
    assert!(deaths >= 5, "{deaths} deaths ended a run");
}

fn hero_like(primary: Profession) -> Character {
    Character::new().professions(primary, None)
}

// Drake Flesh. The maps, skills and heroes are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and GWA2_ID_Heroes.au3

const RILOHN_REFUGE: MapId = MapId(425);
const WHIRLWIND_ATTACK: u32 = 2107;
const MARK_OF_PAIN: u32 = 150;

fn drakes() -> Scenario {
    let area = Area {
        outpost: (RILOHN_REFUGE, at(-15_400., 12_000.)),
        out: at(-15_390., 8_000.),
        area: (MapId(384), at(-15_000., 8_800.)),
        back: at(-15_600., 9_750.),
    };
    let drake = |x, y| Foe::at(x, y).health(400).damage(2).drops(Stuff::gold(10));
    let player = Character::new()
        .professions(Profession::Warrior, Some(Profession::Necromancer))
        .health(3_000);
    let whirlwind = SimSkill::damage(WHIRLWIND_ATTACK, 1_000)
        .adrenaline(130)
        .around(range::NEARBY)
        .range(range::ADJACENT);
    area.scenario(|map| {
        map.group(5, drake(-11_900., 9_000.))
            .group(5, drake(-7_950., 11_500.))
    })
    .player(player)
    .available(HeroId(6), hero_like(Profession::Warrior))
    .available(
        HeroId(3),
        hero_like(Profession::Monk).skill(SimSkill::heal(1, 10)),
    )
    .knows(whirlwind)
    .knows(
        SimSkill::damage(MARK_OF_PAIN, 1)
            .hexes()
            .recharge(ms(20_000)),
    )
}

#[test]
fn drake_flesh_pulls_two_groups_and_kills_them_at_once() {
    let sim = play_farm("drake_flesh", drakes());
    assert_eq!(map_of(&sim), RILOHN_REFUGE);
    let expected = [
        // Koss: Enduring Harmony, "Make Haste!", "Help Me!", Bladeturn Refrain. The first skill of Tahlkora takes longer
        1574,
        1591,
        1594,
        1580,
        1,
        // "I Am Unstoppable!", Protector's Defense, Hundred Blades, Wary Stance
        MARK_OF_PAIN,
        2356,
        810,
        381,
        377,
        // Ebon Battle Standard of Honor, Soldier's Defense
        2233,
        1699,
        MARK_OF_PAIN,
        WHIRLWIND_ATTACK,
    ];
    assert_eq!(used(&sim), expected);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (10, 100));
}

#[test]
fn drake_flesh_ends_well_when_it_is_interrupted() {
    ends_well_whenever("drake_flesh", RILOHN_REFUGE, drakes);
}
