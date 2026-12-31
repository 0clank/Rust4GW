exec(open('../edit1.py',encoding='utf8').read().split("sub('crates/gw-core")[0])
p='crates/gw-record/src/world.rs';t=open(p,encoding='utf8',newline='').read().replace('\r\n','\n')
a=t.index("    /// Only what weapons do. Skills that ignore armor are told in another way.\n");b=t.index("    /// Nobody uses the same skill again within `soon`.")
crlf='\r\n' in open(p,encoding='utf8',newline='').read()
t=t[:a]+t[b:]
t=t.replace("            in_sight: BTreeMap::new(),\n","            in_sight: BTreeMap::new(),\n            summoned: BTreeMap::new(),\n",1)
t=t.replace("mod basics;\n","mod basics;\nmod blows;\n",1).replace("pub use basics::{Basics, Blessing, Unmet};\n","pub use basics::{Basics, Blessing, Unmet};\nuse blows::{Blow, Summoned};\n",1)
open(p,'w',encoding='utf8',newline='').write(t.replace('\n','\r\n') if crlf else t)
sub('crates/gw-record/src/world/foes.rs',[
('    fn measures(&self) -> [(&\'static str, &Counts); 10] {','    fn measures(&self) -> [(&\'static str, &Counts); 11] {'),
('    pub(super) fn measures_mut(&mut self) -> [(&\'static str, &mut Counts); 10] {','    pub(super) fn measures_mut(&mut self) -> [(&\'static str, &mut Counts); 11] {'),
('            ("attacks", &self.attacks),\n','            ("attacks", &self.attacks),\n            ("plain_damage", &self.plain_damage),\n'),
('            ("attacks", &mut self.attacks),\n','            ("attacks", &mut self.attacks),\n            ("plain_damage", &mut self.plain_damage),\n'),
])
sub('crates/gw-record/src/world/facts.rs',[('        ("attacks ended with", &numbers.attacks),\n','        ("attacks ended with", &numbers.attacks),\n        ("damage to spirits and minions, as if they had 60 armor", &numbers.plain_damage),\n')])
sub('crates/gw-record/src/world/schema.sql',[("    ('attacks', 'how its attacks on anybody ended: hit, critical, failed (blocked or missed) or stopped'),\n","    ('attacks', 'how its attacks on anybody ended: hit, critical, failed (blocked or missed) or stopped'),\n    ('plain_damage', 'points that spirits and minions lost by a normal hit without a skill, as if they had 60 armor'),\n")])
