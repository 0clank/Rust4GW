import re,sys
def sub(p,pairs):
    t=open(p,encoding='utf8',newline='').read();crlf='\r\n' in t;t=t.replace('\r\n','\n')
    for a,b in pairs:
        assert t.count(a)==1,(p,t.count(a),a[:80]);t=t.replace(a,b)
    open(p,'w',encoding='utf8',newline='').write(t.replace('\n','\r\n') if crlf else t)
sub('crates/gw-core/src/fight.rs',[
("    pub const ATTACK_STOPPED: u32 = 3;\n","    pub const ATTACK_STOPPED: u32 = 3;\n    pub const ATTACK_STARTED: u32 = 4;\n"),
("    pub const INSTANT_SKILL: u32 = 48;\n","    pub const INSTANT_SKILL: u32 = 48;\n    /// The value is the number of the skill, here and in the next one.\n    pub const ATTACK_SKILL_STARTED: u32 = 50;\n    /// Also a skill that is not an attack and takes time to cast.\n    pub const SKILL_STARTED: u32 = 60;\n"),
('            4 => "attack_started",','            Self::ATTACK_STARTED => "attack_started",'),
('            50 => "attack_skill_started",','            Self::ATTACK_SKILL_STARTED => "attack_skill_started",'),
('            60 => "skill_started",','            Self::SKILL_STARTED => "skill_started",'),
])
sub('crates/gw-record/src/world.rs',[
("""    /// How its attacks on anybody ended: `hit`, `critical`, `failed` or `stopped`. Failed are those that were blocked or missed.
    pub attacks: Counts,
""","""    /// How its attacks on anybody ended: `hit`, `critical`, `failed` or `stopped`. Failed are those that were blocked or missed.
    pub attacks: Counts,
    /// Points that spirits and minions lost by its normal hits, as if they had 60 armor. Attack skills do not count.
    pub plain_damage: Counts,
"""),
("const TWICE: u64 = 500;\n","""const TWICE: u64 = 500;
/// A look at who casts comes up to so many milliseconds after the message about it: 28,400 of 28,450 recorded ones did.
const LATE_LOOK: u64 = 2_000;
"""),
("    used: BTreeMap<u32, u64>,\n","    used: BTreeMap<u32, u64>,\n    blow: Option<Blow>,\n"),
("    in_sight: BTreeMap<u32, Seen>,\n","    in_sight: BTreeMap<u32, Seen>,\n    /// Spirits and minions of the party.\n    summoned: BTreeMap<u32, Summoned>,\n"),
("                self.party.remove(&agent);\n                match side {","                self.party.remove(&agent);\n                self.summoned.remove(&agent);\n                match side {"),
("""                    Side::Spirit => {
                        self.spirits.insert(model);
                    }
                    Side::Minion | Side::Npc => {}
""","""                    Side::Spirit => {
                        self.spirits.insert(model);
                        self.summoned.insert(agent, Summoned::spirit(level));
                    }
                    Side::Minion => {
                        self.summoned.insert(agent, Summoned::minion(level));
                    }
                    Side::Npc => {}
"""),
("""                by,
                id,
                points,
                ..
            } => self.hears_hit(agent, by, id, points),
""","""                by,
                id,
                part,
                points,
                ..
            } => self.hears_hit((agent, by), id, part, points),
"""),
("""                FightMessage::INSTANT_SKILL => {
                    let skill = value as u32;
                    let info = gw_data::skills::info(SkillId(skill));
                    let name = info.map(|skill| skill.name.to_owned());
                    self.hears_cast(t, agent, skill, name);
                }
""","""                FightMessage::ATTACK_STARTED => self.begins(agent, target, true),
                // Onslaught and others with a very short time to cast are over before a look can see them
                FightMessage::INSTANT_SKILL
                | FightMessage::ATTACK_SKILL_STARTED
                | FightMessage::SKILL_STARTED => {
                    let skill = value as u32;
                    let info = gw_data::skills::info(SkillId(skill));
                    let name = info.map(|skill| skill.name.to_owned());
                    let is_attack = id == FightMessage::ATTACK_SKILL_STARTED;
                    self.begins(agent, target.filter(|_| is_attack), false);
                    self.hears_cast(t, agent, (skill, name), TWICE);
                }
"""),
("            What::Casts { agent, skill, name } => self.hears_cast(t, agent, skill, name),","            What::Casts { agent, skill, name } => {\n                self.hears_cast(t, agent, (skill, name), LATE_LOOK);\n            }"),
("    fn hears_cast(&mut self, t: u64, agent: u32, skill: u32, name: Option<String>) {","    /// Nobody uses the same skill again within `soon`.\n    fn hears_cast(\n        &mut self,\n        t: u64,\n        agent: u32,\n        (skill, name): (u32, Option<String>),\n        soon: u64,\n    ) {"),
("before.is_some_and(|before| t - before < TWICE)","before.is_some_and(|before| t - before < soon)"),
("""                for agent in agents {
                    self.places.remove(&agent);
""","""                for agent in agents {
                    self.summoned.remove(&agent);
                    self.places.remove(&agent);
"""),
])
