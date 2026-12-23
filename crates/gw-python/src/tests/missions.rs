//! The scripts of bots/missions, as in `farms`.

use super::farms::*;
use super::*;

// War Supply Keiran

const HALL_OF_MONUMENTS: MapId = MapId(646);
const AUSPICIOUS_BEGINNINGS: MapId = MapId(849);
const KEIRAN: &str = "missions/war_supply_keiran";
const BOW: ModelId = ModelId(35829);
const MIKU: ModelId = ModelId(8433);
// Utils-Agents.au3: CreateMobsPriorityMap. A foe that dies first, and one that dies last
const SAVANT: ModelId = ModelId(8251);
const FANATIC: ModelId = ModelId(8247);
const FIRE_STORM: SkillId = SkillId(197);
// The skills of the disguise. What they do here is made up
const SNIPER_SHOT: u32 = 3235;
const GRAVESTONE_MARKER: u32 = 3236;
const TERMINAL_VELOCITY: u32 = 3237;
const RAIN_OF_ARROWS: u32 = 3249;
const RELENTLESS_ASSAULT: u32 = 3238;
const NATURES_BLESSING: u32 = 3239;

/// Another map at Wintersday, and the program goes by the date of today.
fn eye_of_the_north() -> MapId {
    gw_data::maps::by_name("EYE_OF_THE_NORTH", std::time::SystemTime::now()).unwrap()
}

/// The disguise, and what the mission does by itself: it ends 5 seconds after the last foe is dead.
fn go_on(world: &mut World) {
    let skill = |id| SimSkill::damage(id, 60).recharge(ms(8_000)).range(1_250.);
    world.change_skills(&[
        skill(SNIPER_SHOT),
        skill(GRAVESTONE_MARKER).hexes(),
        skill(TERMINAL_VELOCITY),
        skill(RAIN_OF_ARROWS),
        skill(RELENTLESS_ASSAULT),
        SimSkill::heal(NATURES_BLESSING, 300).recharge(ms(6_000)),
    ]);
    fn look(world: &mut World) {
        if !world.foes().is_empty() && world.foes().iter().all(Agent::is_dead) {
            world.after(ms(5_000), |world| world.change_map(HALL_OF_MONUMENTS));
        } else {
            world.after(ms(1_000), look);
        }
    }
    world.after(ms(5_000), look);
}

fn hall(player: Character, fill: impl FnOnce(Map) -> Map) -> Scenario {
    let mission = Map::explorable(AUSPICIOUS_BEGINNINGS, at(11_800., -5_300.));
    let pool = Npc::at(-6_662., 6_584.).answer(DialogId(0x64B), |world| {
        world.change_map(AUSPICIOUS_BEGINNINGS);
        world.after(ms(4_000), go_on);
    });
    let gwen = Npc::at(-6_583., 6_672.).answer(DialogId(0x8A), |world| {
        assert!(world.give(Stuff::new(BOW).kind(5)));
    });
    let hall = Map::explorable(HALL_OF_MONUMENTS, at(-6_000., 6_000.))
        .npc(pool)
        .npc(gwen);
    let eye = Map::outpost(eye_of_the_north(), at(-3_000., 3_800.));
    let eye = eye.exit(at(-4_779., 5_209.), HALL_OF_MONUMENTS, at(-6_000., 6_000.));
    Scenario::new(eye)
        .map(hall)
        .map(fill(mission))
        .player(player.reach(1_250.).damage(40))
}

fn mission() -> Scenario {
    hall(Character::new().health(600), |map| {
        let foe = |x, y| Foe::at(x, y).damage(15);
        map.npc(Npc::at(11_500., -5_300.).model(MIKU))
            .foe(foe(10_700., -6_300.).model(FANATIC))
            .foe(foe(10_700., -6_305.).model(SAVANT))
            .foe(foe(5_000., -8_600.).uses(FIRE_STORM))
            .foe(foe(-15_500., -8_000.))
    })
    .carries(Stuff::new(BOW).kind(5))
}

fn died(sim: &Sim) -> Vec<AgentId> {
    let died = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::Died(id) => Some(id),
        _ => None,
    });
    died.collect()
}

#[test]
fn keiran_kills_all_until_the_mission_ends() {
    let sim = play_farm(KEIRAN, mission());
    assert_eq!(map_of(&sim), eye_of_the_north());
    assert_eq!(is_dead(&sim), 4);
    // The savant dies first, although the fanatic is closer
    let died = died(&sim);
    assert!(died[0].0 > died[1].0, "{died:?}");
    // Keiran's bow to come in, and the other one to fight
    let sets = sim.commands().into_iter();
    let sets = sets.filter_map(|(_, command)| match command {
        Command::ChangeWeaponSet(set) => Some(set.number()),
        _ => None,
    });
    assert_eq!(sets.collect::<Vec<_>>(), [4, 3]);
    let skills = used(&sim);
    assert_eq!(skills[0], RAIN_OF_ARROWS);
    // Only against the hex of the marker, and not without a condition
    let place = |skill| skills.iter().position(|id| *id == skill);
    assert!(place(SNIPER_SHOT) > place(GRAVESTONE_MARKER));
    assert_eq!(place(RELENTLESS_ASSAULT), None);
}

#[test]
fn keiran_interrupts_fire_storm_and_leaves_the_place() {
    let sim = play_farm(KEIRAN, mission());
    let caster = died(&sim)[2];
    let commands = sim.commands().into_iter().map(|(_, command)| command);
    let mut commands = commands.skip_while(
        |command| !matches!(command, Command::UseSkill { target, .. } if *target == Some(caster)),
    );
    let Some(Command::UseSkill { slot, .. }) = commands.next() else {
        panic!("no skill was used on it");
    };
    assert_eq!(slot.number(), 3);
    // Not towards the foe, as after other skills
    let to = commands.find_map(|command| match command {
        Command::Move(to) => Some(to),
        _ => None,
    });
    assert!(to.unwrap().distance_to(at(5_000., -8_600.)) > 300.);
}

#[test]
fn keiran_heals_and_picks_up() {
    let scenario = hall(Character::new().health(600), |map| {
        let foe = Foe::at(-15_500., -8_000.).damage(40).health(900);
        map.foe(foe.drops(Stuff::gold(70)))
    });
    let sim = play_farm(KEIRAN, scenario.carries(Stuff::new(BOW).kind(5)));
    assert!(used(&sim).contains(&NATURES_BLESSING));
    assert_eq!(sim.world(|world| world.gold().carried), 70);
}

#[test]
fn keiran_gets_his_bow_from_gwen() {
    let scenario = hall(Character::new().health(600), |map| {
        map.foe(Foe::at(-15_500., -8_000.).damage(1))
    });
    let sim = play_farm(KEIRAN, scenario);
    assert_eq!(sim.world(|world| world.carried(BOW)), 1);
}

#[test]
fn keiran_fails_if_the_mission_does_not_end_or_ends_early() {
    // Nobody is there, so nobody dies
    let nobody = hall(Character::new(), |map| map).carries(Stuff::new(BOW).kind(5));
    let run = play_on(&bot(KEIRAN), &nobody.start());
    assert!(run.error().contains("the end of the mission"), "{run:?}");

    let early = mission().at(ms(120_000), |world| world.change_map(HALL_OF_MONUMENTS));
    let sim = early.start();
    let run = play_on(&bot(KEIRAN), &sim);
    assert!(run.error().contains("the mission ended before"), "{run:?}");
    assert_eq!(map_of(&sim), eye_of_the_north());
}

#[test]
fn keiran_ends_well_when_it_is_interrupted() {
    ends_well_whenever(KEIRAN, eye_of_the_north(), mission);
}
