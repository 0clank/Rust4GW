//! Zodiac of bots/farms, as in `farms`: the only bot that goes in with a scroll and stays there for the runs after it.

use super::farms::*;
use super::froggy::{answers, visits, when_at};
use super::*;

// GWA2_ID_Maps.au3, GWA2_ID_Items.au3, GWA2_ID_Skills.au3 and Zodiac.au3
const HOUSE_ZU_HELTZER: MapId = MapId(77);
const WARREN: MapId = MapId(266);
const SCROLL: ModelId = ModelId(3256);
const CUPCAKE: ModelId = ModelId(22269);
const DRINKER: ModelId = ModelId(3794);
const WHIRLING_DEFENSE: u32 = 450;
const WINNOWING: u32 = 463;
const DEADLY_PARADOX: u32 = 572;
const SHADOW_FORM: u32 = 826;
const CAUTERY_SIGNET: u32 = 1588;
/// 4 groups of 7.
const DRINKERS: usize = 28;

/// What a test changes.
#[derive(Clone, Copy)]
struct Warren {
    scrolls: u32,
    /// What the scrolls do.
    lets_in: bool,
    has_challenge: bool,
    has_drinkers: bool,
}

const GOOD: Warren = Warren {
    scrolls: 1,
    lets_in: true,
    has_challenge: true,
    has_drinkers: true,
};

fn kaineng_center() -> MapId {
    gw_data::maps::by_name("KAINENG_CENTER", std::time::SystemTime::now()).unwrap()
}

/// Two of the seven are nearly dead after Whirling Defense.
fn group(x: f32, y: f32) -> impl Iterator<Item = Foe> {
    (0..7).map(move |number| {
        let foe = Foe::at(x + 10. * number as f32, y).model(DRINKER);
        let health = if number < 2 { 1_050 } else { 1_000 };
        foe.health(health).damage(2).drops(Stuff::gold(10))
    })
}

/// The way to the third group leads over the place of the last one, which is only there later.
fn add_last_group(world: &mut World) {
    when_at(world, WARREN, at(19_100., 3_100.), |world| {
        group(14_800., -100.).for_each(|foe| world.add_foe(foe));
        // For the next run
        world.after(ms(60_000), add_last_group);
    });
}

/// The party is in the Warren as soon as a scroll is gone.
fn wait_for_scroll(world: &mut World, left: u32) {
    let now = world.carried(SCROLL);
    if now < left {
        world.change_map(WARREN);
    }
    world.after(ms(100), move |world| wait_for_scroll(world, now));
}

impl Warren {
    fn town(self) -> Map {
        let priest = Npc::at(5_390., 1_524.).takes(Faction::Kurzick);
        Map::outpost(HOUSE_ZU_HELTZER, at(5_000., 1_500.)).npc(priest)
    }

    fn outpost(self) -> Map {
        let outpost = Map::outpost(WARREN, at(0., 0.));
        if self.has_challenge {
            outpost.challenge(WARREN)
        } else {
            outpost
        }
    }

    fn inside(self) -> Map {
        let inside = Map::explorable(WARREN, at(13_500., 9_500.));
        if !self.has_drinkers {
            return inside;
        }
        let places = [(6_500., 3_250.), (9_750., -550.), (18_300., 3_000.)];
        let foes = places.into_iter().flat_map(|(x, y)| group(x, y));
        foes.fold(inside, Map::foe)
    }

    /// The first map is where the player is.
    fn begins(self, maps: [Map; 3]) -> Scenario {
        let vash = Npc::at(4_050., -2_150.)
            .answer(DialogId(0x81), |_| {})
            .answer(DialogId(0x80_0009), |_| {})
            .answer(DialogId(0x80_000B), move |world| {
                if self.lets_in {
                    world.change_map(WARREN);
                }
            });
        let [first, second, third] = maps;
        let player = Character::new()
            .professions(Profession::Ranger, Some(Profession::Assassin))
            .health(3_000)
            .energy(200);
        let hero = Character::new().professions(Profession::Paragon, None);
        let mut scenario = Scenario::new(first)
            .map(second)
            .map(third)
            .map(Map::outpost(kaineng_center(), at(3_000., -1_500.)).npc(vash))
            .player(player)
            .available(HeroId(11), hero)
            .carries(
                Stuff::new(CUPCAKE)
                    .stack(5)
                    .effect(SkillId(1945), ms(600_000)),
            )
            .knows(
                SimSkill::new(SHADOW_FORM, Effect::Nothing)
                    .activation(ms(1_000))
                    .recharge(ms(20_000)),
            )
            .knows(at_once(DEADLY_PARADOX))
            .knows(SimSkill::damage(WHIRLING_DEFENSE, 1_000).around(range::EARSHOT));
        if self.scrolls > 0 {
            scenario = scenario.carries(Stuff::new(SCROLL).stack(self.scrolls));
        }
        if self.has_drinkers {
            scenario = scenario.at(ms(0), add_last_group);
        }
        if self.lets_in {
            scenario = scenario.at(ms(0), |world| wait_for_scroll(world, 0));
        }
        scenario
    }

    fn in_town(self) -> Scenario {
        self.begins([self.town(), self.outpost(), self.inside()])
    }

    fn in_warren(self) -> Scenario {
        self.begins([self.outpost(), self.inside(), self.town()])
    }
}

/// The bot in a bonus week of the Factions elite missions, or in another one.
fn in_week(is_bonus: bool) -> (Folder, PathBuf) {
    let folder = Folder::new();
    let source = bot("zodiac");
    let script = fs::read_to_string(source.with_extension("py")).unwrap();
    let today = "is_factions_week(datetime.now(timezone.utc))";
    assert!(script.contains(today));
    let answer = if is_bonus { "True" } else { "False" };
    folder.write("zodiac.py", &script.replace(today, answer));
    let bot = folder.write("zodiac.json", &fs::read_to_string(&source).unwrap());
    (folder, bot)
}

fn run_with(scenario: Scenario, control: Control) -> (Run, Sim) {
    let (_folder, bot) = in_week(false);
    let sim = scenario.start();
    (play_with(&bot, &sim, control), sim)
}

fn run(scenario: Scenario) -> (Run, Sim) {
    run_with(scenario, Control::new())
}

fn scrolls(sim: &Sim) -> u32 {
    sim.world(|world| world.carried(SCROLL))
}

fn is_in_outpost_of_warren(sim: &Sim) -> bool {
    let map = sim.map().unwrap();
    map.id == WARREN && map.instance == Instance::Outpost
}

#[test]
fn zodiac_uses_one_scroll_and_stays_for_the_next_runs() {
    let (_folder, bot) = in_week(false);
    let sim = GOOD.in_town().start();
    let first = play_on(&bot, &sim);
    assert_eq!(first.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(first.messages(Level::Warning), [""; 0]);
    assert_eq!(first.steps().len(), 5);
    assert_eq!(scrolls(&sim), 0);
    assert_eq!(is_dead(&sim), DRINKERS);
    assert!(is_in_outpost_of_warren(&sim));
    let used = used(&sim);
    let count = |id| used.iter().filter(|skill| **skill == id).count();
    assert_eq!((count(WHIRLING_DEFENSE), count(WINNOWING)), (4, 4));
    assert!(count(SHADOW_FORM) >= 4);
    assert_eq!(count(SHADOW_FORM), count(DEADLY_PARADOX));
    assert_eq!(sim.world(|world| world.carried(CUPCAKE)), 4);

    // There is no scroll left, and none is needed
    let second = play_on(&bot, &sim);
    assert_eq!(second.result, Ok(()));
    assert_eq!(second.messages(Level::Warning), [""; 0]);
    let around = [WARREN, WARREN];
    assert_eq!(
        visits(&sim),
        [&[HOUSE_ZU_HELTZER, WARREN][..], &around, &around].concat()
    );
    assert_eq!(is_dead(&sim), 2 * DRINKERS);
    assert!(is_in_outpost_of_warren(&sim));
}

#[test]
fn zodiac_keeps_the_scroll_when_the_player_is_in_the_warren() {
    let (run, sim) = run(GOOD.in_warren());
    assert_eq!(run.result, Ok(()));
    assert_eq!((scrolls(&sim), is_dead(&sim)), (1, DRINKERS));

    // Still inside, as the last run was stopped there
    let (_folder, bot) = in_week(false);
    let control = Control::new();
    let button = control.clone();
    let sim = GOOD
        .in_warren()
        .at(ms(30_000), move |_| button.stop())
        .start();
    let stopped = play_with(&bot, &sim, control);
    assert_eq!(stopped.result, Err(Error::Stopped));
    assert!(!is_in_outpost_of_warren(&sim));
    assert_eq!(play_on(&bot, &sim).result, Ok(()));
    assert_eq!(scrolls(&sim), 1);
    assert!(is_in_outpost_of_warren(&sim));
}

#[test]
fn zodiac_leaves_the_warren_to_donate_and_comes_back_with_a_scroll() {
    let factions = Factions {
        kurzick: 10_000,
        kurzick_max: 10_000,
        ..Factions::default()
    };
    let (run, sim) = run(GOOD.in_warren().factions(factions));
    assert_eq!(run.result, Ok(()));
    assert_eq!(visits(&sim)[..2], [WARREN, HOUSE_ZU_HELTZER]);
    assert_eq!(scrolls(&sim), 0);
}

#[test]
fn zodiac_is_refused_without_a_scroll() {
    let poor = Warren { scrolls: 0, ..GOOD };
    let (none, sim) = run(poor.in_town());
    let Err(Error::Refused(text)) = &none.result else {
        panic!("{:?}", none.result);
    };
    assert!(text.contains("there is no Passage Scroll"), "{text}");
    assert_eq!(visits(&sim), [HOUSE_ZU_HELTZER]);
    assert_eq!(sim.world(|world| world.carried(CUPCAKE)), 5);

    // One that does nothing is not tried twice
    let shut = Warren {
        scrolls: 3,
        lets_in: false,
        ..GOOD
    };
    let (nothing, sim) = run(shut.in_town());
    let refused =
        matches!(&nothing.result, Err(Error::Refused(text)) if text.contains("did not lead"));
    assert!(refused, "{:?}", nothing.result);
    assert!(scrolls(&sim) >= 2);
}

#[test]
fn zodiac_goes_in_for_free_in_the_bonus_week() {
    let (_folder, bot) = in_week(true);
    let sim = GOOD.in_town().start();
    assert_eq!(play_on(&bot, &sim).result, Ok(()));
    assert_eq!(answers(&sim), [0x81, 0x80_0009, 0x80_000B]);
    assert_eq!((scrolls(&sim), is_dead(&sim)), (1, DRINKERS));

    let shut = Warren {
        lets_in: false,
        ..GOOD
    };
    let sim = shut.in_town().start();
    let run = play_on(&bot, &sim);
    let refused = matches!(&run.result, Err(Error::Refused(text)) if text.contains("Vash"));
    assert!(refused, "{:?}", run.result);
    assert_eq!(scrolls(&sim), 1);
}

#[test]
fn zodiac_knows_the_bonus_weeks() {
    // Utils.au3: IsFactionsEliteBonusWeek, from Monday 15:00 UTC for a week, every nine weeks
    let folder = Folder::new();
    let source = fs::read_to_string(bot("zodiac").with_extension("py")).unwrap();
    folder.write("the_zodiac.py", &source);
    let script = "from datetime import datetime, timezone\nimport the_zodiac\n\ndef run(gw):\n    \
        for day, hour in [(13, 14), (13, 15), (20, 14), (20, 15)]:\n        \
        print(the_zodiac.is_factions_week(datetime(2026, 7, day, hour, tzinfo=timezone.utc)))\n    \
        print(the_zodiac.is_factions_week(datetime(2026, 9, 14, 15, tzinfo=timezone.utc)))\n";
    let run = play_on(&folder.bot_with("", script), &scenario(field()).start());
    assert_eq!(run.result, Ok(()));
    let said = run.messages(Level::Info);
    let answers = said.iter().filter(|text| ["True", "False"].contains(text));
    assert_eq!(
        answers.copied().collect::<Vec<_>>(),
        ["False", "True", "True", "False", "True"]
    );
}

#[test]
fn zodiac_fails_when_the_challenge_does_not_start() {
    let shut = Warren {
        has_challenge: false,
        ..GOOD
    };
    let (run, sim) = run(shut.in_warren());
    let error = run.error();
    assert!(error.contains("entering the challenge"), "{error}");
    // The next run can try again without a scroll
    assert!(is_in_outpost_of_warren(&sim));
    assert_eq!(scrolls(&sim), 1);
}

#[test]
fn zodiac_fails_without_drinkers() {
    let empty = Warren {
        has_drinkers: false,
        ..GOOD
    };
    let error = run(empty.in_warren()).0.error();
    assert!(error.contains("no Greater Blood Drinkers"), "{error}");
}

#[test]
fn zodiac_finishes_the_last_ones_and_has_conditions_removed() {
    // In the challenge, which begins after the party has rested for 10 s
    let scenario = GOOD.in_warren().at(ms(25_000), |world| {
        if let Some(player) = world.player() {
            world.change(player.id, |player| {
                player.effects |= Agent::EFFECT_CONDITION
            });
        }
    });
    let (run, sim) = run(scenario);
    assert_eq!(run.result, Ok(()));
    let attacks = sim.commands().into_iter();
    let attacks = attacks.filter(|(_, sent)| matches!(sent, Command::Attack(_)));
    assert!(attacks.count() > 0);
    assert!(used(&sim).contains(&CAUTERY_SIGNET));
}

#[test]
fn zodiac_ends_well_when_it_is_interrupted() {
    let (whole, sim) = run(GOOD.in_town());
    assert_eq!(whole.result, Ok(()));
    let length = now(&sim);
    for part in [0.1, 0.3, 0.5, 0.7, 0.9] {
        let moment = length.mul_f64(part);
        let control = Control::new();
        let button = control.clone();
        let stopped = GOOD.in_town().at(moment, move |_| button.stop());
        let (stopped, sim) = run_with(stopped, control);
        assert_eq!(stopped.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
        if part < 0.3 {
            continue;
        }

        let dies = GOOD.in_town().at(moment, |world| world.kill_player());
        let (died, sim) = run(dies);
        let error = died.error();
        assert!(error.contains("the player died"), "{moment:?}: {error}");
        let late = now(&sim) - moment;
        assert!(late < ms(30_000), "{late:?} after dying at {moment:?}");
        // So that the next run needs no scroll
        assert!(is_in_outpost_of_warren(&sim));
    }
}
