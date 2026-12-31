exec(open('../edit1.py',encoding='utf8').read().split("sub('crates/gw-core")[0])
sub('crates/gw-sim/src/world/contagion.rs',[
('const DEMON: &str = "Demon";\n','const DEMON: &str = "Demon";\nconst PLANT: &str = "Plant";\n'),
("""    kind(unit) == Some(Kind::Named(DEMON))
}
""","""    kind(unit) == Some(Kind::Named(DEMON))
}

pub(super) fn is_plant(unit: &Unit) -> bool {
    kind(unit) == Some(Kind::Named(PLANT))
}
"""),
])
sub('crates/gw-sim/src/world/hidden.rs',[
("use super::contagion::is_demon;","use super::contagion::{is_demon, is_plant};"),
("""/// After that it takes between these before it turns""","""/// The same for plants, which turn to the others at once. 9 of 10 recorded Mountain Aloes began their first skill 2 to 2.5 s after they
/// were seen, 6 of them on the party.
const PLANT_COMING_OUT: Duration = ms(2_000);
/// After that it takes between these before it turns"""),
("""            let is_demon = is_demon(&unit);
            let (coming_out, (least, most)) = match is_demon {
                true => (DEMON_COMING_OUT, DEMON_TURNS_TO_OTHERS_AFTER),
                false => (COMING_OUT, TURNS_TO_OTHERS_AFTER),
            };
            unit.free_at = now + coming_out;
            if !is_demon || self.dice.roll() >= DEMON_TURNS_AT_ONCE {
""","""            let is_demon = is_demon(&unit);
            let (coming_out, turns_at_once, (least, most)) = if is_demon {
                let share = DEMON_TURNS_AT_ONCE;
                (DEMON_COMING_OUT, share, DEMON_TURNS_TO_OTHERS_AFTER)
            } else if is_plant(&unit) {
                (PLANT_COMING_OUT, 1.0, (ms(0), ms(0)))
            } else {
                (COMING_OUT, 0.0, TURNS_TO_OTHERS_AFTER)
            };
            unit.free_at = now + coming_out;
            if turns_at_once < 1.0 && self.dice.roll() >= turns_at_once {
"""),
])
sub('crates/gw-sim/tests/hidden.rs',[
("""/// Saoshang Trail: mantids hide around one that everybody sees.
""","""/// Recorded in Ice Cliff Chasms: 9 of 10 Mountain Aloes began their first skill 2 to 2.5 s after they were seen, mostly on the party.
#[test]
fn plants_turn_to_the_party_as_soon_as_they_have_come_out() {
    let own = first_deeds("Plant", true);
    assert_eq!(how_many(&own, 2_000, 2_600), 40, "{own:?}");
    let others = first_deeds("Plant", false);
    assert_eq!(how_many(&others, 2_000, 2_600), 40, "{others:?}");
}

/// Saoshang Trail: mantids hide around one that everybody sees.
"""),
])
