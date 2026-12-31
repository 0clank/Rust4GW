exec(open('../edit1.py',encoding='utf8').read().split("sub('crates/gw-core")[0])
sub('crates/gw-record/tests/world.rs',[
("""    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        hit(7, 16, -6),
        hit(7, 16, -6),
        hit(7, 17, -16),
""","""    let attack = told(7, 1, 4);
    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        attack.clone(),
        hit(7, 16, -6),
        // Of a spell, because nobody began to attack since the last one
        hit(7, 16, -90),
        attack.clone(),
        hit(7, 16, -6),
        attack.clone(),
        hit(7, 17, -16),
        // It uses a skill instead, and what hits then is that
        attack,
        told(7, 1, 60),
        hit(7, 16, -90),
"""),
("""    assert_eq!(numbers.critical_damage, counts(&[("16", 1)]));
}
""","""    assert_eq!(numbers.critical_damage, counts(&[("16", 1)]));
}

/// Spirits have 6 armor for each level, so 100 on one of level 15 is 168 on 60 armor.
#[test]
fn plain_hits_on_spirits_and_minions_tell_how_hard_a_foe_hits() {
    let home = Home::new("plain");
    let seen = |agent: u32, side: &str, level: u8| {
        format!(
            r#"{{"t":1500,"is":"seen","agent":{agent},"side":"{side}","model":4280,"level":{level},"boss":false}}"#
        )
    };
    let told = |target: u32, id: u32| {
        format!(
            r#"{{"t":2000,"is":"told","agent":7,"target":{target},"id":{id},"value":0,"ago":5}}"#
        )
    };
    let hit = |agent: u32, id: u32, part: f32| {
        format!(
            r#"{{"t":2000,"is":"hit","agent":{agent},"by":7,"id":{id},"part":{part},"ago":5}}"#
        )
    };
    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        seen(50, "spirit", 15),
        seen(51, "minion", 20),
        // A fifth of 450 health
        told(50, 4),
        hit(50, 16, -0.2),
        told(51, 4),
        hit(51, 16, -0.1),
        // Critical ones and attack skills say nothing about it
        told(51, 4),
        hit(51, 17, -0.1),
        told(51, 50),
        hit(51, 16, -0.1),
    ];
    home.add(1, &lines.join("\\n"));
    let numbers = home.foes()[0].stats[0].clone();
    let expected = [("151".to_owned(), 1), ("48".to_owned(), 1)];
    assert_eq!(numbers.plain_damage, expected.into());
    assert_eq!(numbers.attacks["hit"], 3);
}

/// Seen in Ice Cliff Chasms: Chilling Wisps used Onslaught ten times, which takes a quarter of a second, and no look saw it.
#[test]
fn a_skill_that_is_over_at_once_is_known_by_its_message() {
    let home = Home::new("quick");
    let told = |t: u64, id: u32, skill: u32| {
        format!(r#"{{"t":{t},"is":"told","agent":7,"id":{id},"value":{skill},"ago":5}}"#)
    };
    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        told(2000, 60, 1754),
        told(4000, 50, 332),
        // The look that sees the same one comes later
        told(6000, 60, 105),
        r#"{"t":6700,"is":"casts","agent":7,"skill":105,"name":"Deathly Swarm"}"#.to_owned(),
        told(9000, 60, 105),
    ];
    home.add(1, &lines.join("\\n"));
    let skills = home.foes()[0].stats[0].skills.clone();
    let times: Vec<_> = skills.iter().map(|(id, used)| (*id, used.times)).collect();
    assert_eq!(times, [(105, 2), (332, 1), (1754, 1)]);
    assert_eq!(skills[&1754].name.as_deref(), Some("Onslaught"));
    assert_eq!(skills[&105].again_after, Some(2.3));
}
"""),
])
