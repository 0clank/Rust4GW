exec(open('../edit1.py',encoding='utf8').read().split("sub('crates/gw-core")[0])
t=open('crates/gw-record/src/world/db.rs',encoding='utf8').read();i=t.index('];\nconst VERSION');t=t[:i]+'    include_str!("blows.sql"),\n'+t[i:]
open('crates/gw-record/src/world/db.rs','w',encoding='utf8',newline='').write(t)
sub('crates/gw-simulate/src/weapons.rs',[
("""/// Creatures that fight without a weapon can have a rank with it or not. Those that have one hit critically in 6 to 40% of their
/// recorded attacks, and the others in 0 to 3%, with 1 to 5 points on spirits.
const CRITICALS_OF_FIGHTERS: f32 = 0.045;
/// So many hits have to be recorded to tell that.
const ENOUGH_HITS: u32 = 20;
""","""/// Creatures that fight without a weapon can have a rank with it or not. Those that have one hit critically in 16 to 83% of their
/// recorded attacks, and the others in 0 to 12%.
const CRITICALS_OF_FIGHTERS: f32 = 0.14;
/// So many hits have to be recorded to tell that.
const ENOUGH_HITS: u32 = 12;
"""),
("""    /// Some creatures have none for their claws, and are weak with them.
    pub has_rank: bool,
""","""    /// Some creatures have no rank with their claws, and hit as if they had learned nothing.
    pub is_weak: bool,
"""),
("            has_rank: true,\n","            is_weak: false,\n"),
("        if self.has_rank {\n            let (least, most) = self.best;","        if !self.is_weak {\n            let (least, most) = self.best;"),
("""pub fn is_fighter(stats: &[&Numbers]) -> Option<bool> {""","""pub fn has_rank(stats: &[&Numbers]) -> Option<bool> {"""),
("""    (all >= ENOUGH_HITS).then_some(criticals as f32 / all as f32 > CRITICALS_OF_FIGHTERS)
}
""","""    (all >= ENOUGH_HITS).then_some(criticals as f32 / all as f32 > CRITICALS_OF_FIGHTERS)
}

/// Whether creatures without a rank hit by their level, as wands and staves do, and not as if they had rank 0. That makes 3 for each
/// level or nothing, so they are told apart in the middle. Their claws do `least` to `most` damage.
// The wiki only has that wands and staves go by the level. Recorded on 60 armor: Frozen Elementals did 36 points, Stonewolves 28 and foes
// of the same level with wands 14 to 35, but Mantid Monitors 4 and three kinds of Shiro'ken 2 to 4
fn goes_by_level(stats: &[&Numbers], (least, most): (u32, u32)) -> bool {
    let (mut points, mut in_the_middle) = (0.0, 0.0);
    for numbers in stats {
        let harder = if numbers.hard { HARDER_IN_HARD_MODE } else { 0 };
        let usual = (least + most) as f32 / 2.0 + harder as f32;
        let strength = 1.5 * f32::from(numbers.level);
        for (on_usual_armor, count) in &numbers.plain_damage {
            points += on_usual_armor.parse().unwrap_or(0.0) * *count as f32;
            in_the_middle += usual * ((strength - 60.0) / 40.0).exp2() * *count as f32;
        }
    }
    points > in_the_middle
}
"""),
("""        let is_fighter = is_fighter(stats);
        weapon.has_rank = is_fighter.unwrap_or(true);
        let attribute = weapon.attribute.take();
        weapon.attribute = attribute.or_else(|| Some(OWN_WEAPON.to_owned()));
        if is_fighter.is_some() {
            weapon.shot_speed = shot_speed("wand");
            if weapon.has_rank && profession == Some(Profession::Necromancer) {
""","""        let has_rank = has_rank(stats);
        let has_none = has_rank == Some(false);
        let attribute = weapon.attribute.take();
        if !(has_none && goes_by_level(stats, weapon.damage)) {
            weapon.is_weak = has_none;
            weapon.attribute = attribute.or_else(|| Some(OWN_WEAPON.to_owned()));
        }
        if has_rank.is_some() {
            weapon.shot_speed = shot_speed("wand");
            if has_rank == Some(true) && profession == Some(Profession::Necromancer) {
"""),
("        assert!(kappa.has_rank);","        assert!(!kappa.is_weak && kappa.attribute.is_some());"),
("        assert!(!monitor.has_rank);","        assert!(monitor.is_weak);"),
])
sub('crates/gw-simulate/src/lib.rs',[
("weapons::is_fighter(&theirs) == weapons::is_fighter(&stats)","weapons::has_rank(&theirs) == weapons::has_rank(&stats)"),
("if weapon.has_rank { rank(name) } else { 0 }","if weapon.is_weak { 0 } else { rank(name) }"),
])
