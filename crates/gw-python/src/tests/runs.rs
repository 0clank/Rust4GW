//! The runs of bots/runs, as in `farms`.

use super::farms::*;
use super::*;

// Pongmei

const BOREAS_SEABED: MapId = MapId(219);
const PONGMEI_VALLEY: MapId = MapId(211);
const DEATHS_CHARGE: u32 = 952;
const HEART_OF_SHADOW: u32 = 1032;
const SHADOW_FORM: u32 = 826;
const DEADLY_PARADOX: u32 = 572;
const PIOUS_HASTE: u32 = 1543;
const I_AM_UNSTOPPABLE: u32 = 2356;
const PONGMEI: &str = "runs/pongmei";
// GWA2_ID.au3: GADGETID_NM_CHEST
const CHEST: u32 = 4582;

/// The valley with some foes on the way. How long the skills last is made up.
fn valley(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (BOREAS_SEABED, at(-25_000., 1_000.)),
        out: at(-26_200., 2_800.),
        area: (PONGMEI_VALLEY, at(23_000., 1_000.)),
        back: at(24_500., 1_000.),
    };
    let foe = |x, y| Foe::at(x, y).damage(2);
    let player = Character::new()
        .professions(Profession::Dervish, Some(Profession::Assassin))
        .health(9_000)
        .energy(500);
    let scenario = area.scenario(|map| {
        let map = map
            .group(3, foe(17_000., -300.))
            .group(3, foe(11_600., 8_000.))
            .foe(foe(-9_000., 2_000.));
        fill(map)
    });
    scenario
        .player(player)
        .knows(upkept(PIOUS_HASTE, 8, 10))
        .knows(upkept(SHADOW_FORM, 21, 30))
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(at_once(I_AM_UNSTOPPABLE).recharge(ms(20_000)))
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
}

/// One chest near the way, and one that is only close enough to be seen at the full range of the compass.
fn chests() -> Scenario {
    valley(|map| {
        map.chest(at(13_000., -1_000.), CHEST, [Stuff::gold(100)])
            .chest(at(-7_000., 9_000.), CHEST, [Stuff::gold(200)])
    })
    .carries(Stuff::lockpicks(10))
}

#[test]
fn pongmei_opens_the_chests_on_the_way() {
    let sim = play_farm(PONGMEI, chests());
    assert_eq!(map_of(&sim), BOREAS_SEABED);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!(gold, 300);
    assert_eq!(arrivals(&sim, PONGMEI_VALLEY), 1);
    // Shadow Form as soon as foes are ahead, with Deadly Paradox before it each time
    let (forms, paradoxes) = (
        when_used(&sim, SHADOW_FORM),
        when_used(&sim, DEADLY_PARADOX),
    );
    assert!(!forms.is_empty() && paradoxes.len() == forms.len());
    assert!(paradoxes[0] < forms[0]);
    assert!(!when_used(&sim, DEATHS_CHARGE).is_empty());
    assert!(when_used(&sim, PIOUS_HASTE).len() > 10);
}

#[test]
fn pongmei_gets_free_with_heart_of_shadow_and_goes_on() {
    // Something holds the player, and somebody stands behind it
    let blocked = chests()
        .knows(SimSkill::new(HEART_OF_SHADOW, Effect::Nothing).jumps())
        .at(ms(60_000), |world| {
            let me = world.player().unwrap();
            let (cos, sin) = me.rotation;
            let (x, y) = (me.position.x - 400. * cos, me.position.y - 400. * sin);
            world.add_foe(Foe::at(x, y).notices(-1.));
            world.block_player();
        });
    let sim = play_farm(PONGMEI, blocked);
    assert_eq!(sim.world(|world| world.gold().carried), 300);
    // Each spell counts as standing still too, but undisturbed that takes far longer
    assert!(when_used(&sim, HEART_OF_SHADOW)[0] < ms(65_000));
}

#[test]
fn pongmei_fails_without_a_chest() {
    let sim = valley(|map| map).carries(Stuff::lockpicks(1)).start();
    let run = play_on(&bot(PONGMEI), &sim);
    assert!(run.error().contains("no chest was opened"));
    assert_eq!(map_of(&sim), BOREAS_SEABED);
}

#[test]
fn pongmei_does_not_begin_without_lockpicks() {
    let sim = valley(|map| map).start();
    let run = play_on(&bot(PONGMEI), &sim);
    // Refused, so that it is not repeated
    let expected = Error::Refused("there are no lockpicks to open chests".into());
    assert_eq!(run.result, Err(expected));
    assert_eq!(arrivals(&sim, PONGMEI_VALLEY), 0);
}

#[test]
fn pongmei_ends_well_when_it_is_interrupted() {
    ends_well_whenever(PONGMEI, BOREAS_SEABED, chests);
}
