import sys
W='https://wiki.guildwars.com/wiki/'
R=[
("The bot for Raisu Palace takes Talon Silverwing and Danika along, as the recording does, and follows its way. It pulls the patrol from the south and Sword Ancient Kai back into the first room, and runs over the bridge in the room with the portals without fighting",
 "Danny asked for the same path. "+W+"Raisu_Palace: Talon closes the gates to the first portals, and Danika the one to the large room. In the simulation the bot won 59 of 100 runs without pulling, 72 with the first pull and 86 with both. Nearly all lost runs are lost before Talon has closed his gates, because Master Togo or Mhenlo dies", "User, Claude"),
("A goal of a mission can name foes that are attacked `first`, before nearer ones, once spells reach them. In Raisu Palace these are the Shiro'ken Elementalists",
 "In the recording Danny called an elementalist first in each fight. In the simulation their Star Bursts are most of what the allies lose, and 46 instead of 39 of 100 runs were won with it. With the monks or the mesmers first it was not better", "Claude"),
("The goal to kill Kai also counts as reached behind him",
 "In the recording 48 dead Shiro'ken were visible for 45 s, most of them to the tenth of a second. If the rest of the fight after the pull takes longer, the bot does not see him dead any more, and would search the whole map for him", "Claude"),
("Map 225 is the mission Raisu Palace in the database, and not its outpost of the same number",
 "The recorded map is named \"Raisu Palace Mission\". Without this it had none of what the wiki says about the mission. Zen Daijun and Imperial Sanctum are the same", "Claude"),
("Map 271 is a scene, like those whose name begins with \"Cinematic\"",
 "After Raisu Palace a scene plays there, and then the party is in the outpost of Imperial Sanctum. The game calls it \"Imperial Sanctum Mission\"", "Claude"),
("Recorded foes that wander past others who keep their place are a group of their own. Who is nearest comes together first",
 "A patrol in Raisu Palace goes in a circle around the first boss and his guards. Joined to them, all came at once. A foe that looks as if it fought in the first look after arriving, but is far away, still counts for where it stands", "Claude"),
("Ground can work for some seconds and rest for some (`works` and `rests` in `ground_effect`), and can hurt at once whoever steps on it. The acid traps of Raisu Palace do 15 at once and each second for 4 of 8 s, also on the carpet",
 W+"Acid_Trap has 20 each second, and says that the carpet is safe. The recording shows 15, only a part of the time, and hits on the carpet. 4 of 8 s fit 27 hits and 21 times without one best", "Claude"),
("A mission can have allies who come along if the player asks them (`joining`), teams that come again and again (`come_again`), and scenes after which spirits and minions stay where they are (`bring_ahead`)",
 W+"Raisu_Palace: two of six allies can be chosen, each does one thing, and cannot be revived. In the recording two assassins and a mesmer came out of each portal every 20 s, for as long as the gate was open, and the minions came running after each scene", "Claude"),
("Allies who go along set out in Raisu Palace when the player is 600 away, and stop at 300. In all missions they leave a fight once the player is 200 farther away than what makes them set out",
 "The wiki does not say it. Recorded allies used 1 of 222 skills from more than 800 away from the player, though they had foes near them there. Before this they stayed behind in fights", "Claude"),
("Foes attack allies of the mission less often than before (-3.0 instead of -1.6 in `whom.rs`), but use Shroud of Silence, Diversion and Ether Feast on the monks among them",
 "The wiki does not say it. In two recordings of Raisu Palace 5 of 90 other choices were such an ally, and 25 would be by chance. Of those three skills 28 of 50 were on the two monks, and 2 would be by chance", "Claude"),
("The patrol south of the first room sets out for the crossing when the party comes to the end of that room, and wanders about there",
 "The wiki does not mention it. In the recording it wandered about at first, and ran there when the party came to that place", "Claude"),
("Allies of Raisu Palace have 720 health in hard mode, as in Zen Daijun. Talon Silverwing does not use Tiger Stance there, and Danika not Healing Breeze",
 "Measured as in decision 1004: 720 fits all 112 recorded changes of Mhenlo's health, 81 of Master Togo's, 85 of Talon's and 69 of Danika's. "+W+"Danika has Healing Breeze for this mission, but the recording does not show it once in 12 minutes. With both the bot won 81 instead of 61 of 100 runs", "Claude"),
("Master Togo uses Vengeful Weapon and Vengeful Was Khanhei only on himself, and only within 4 s of a hit",
 W+"Master_Togo has both, but does not say when. In three recorded missions all 34 were on himself, 31 of them within 4 s of a hit. In Raisu Palace, where he was hardly hit, he used neither. Before this he spent his energy on the party and used Spirit Rift too seldom", "Claude"),
("Runs of the simulation can also be written down with what the bot says and with the steps of a mission",
 "To see what the bot does at a step", "Claude"),
("In the campaign, Taking Back the Palace is a step of its own that is played by hand, and Raisu Palace is played by its bot",
 "https://guildwars.fandom.com/wiki/Taking_Back_the_Palace: the quest opens the outpost, and no bot plays it yet", "Claude"),
]
n=int(sys.argv[1])
p='docs/decisions.md'; s=open(p,encoding='utf8',newline='').read()
assert f'| {n-1} |' in s and f'| {n} |' not in s
if not s.endswith('\n'): s+='\n'
for i,(what,why,who) in enumerate(R):
    assert '|' not in what+why
    s+=f'| {n+i} | 2026-12-31 | {what} | {why} | {who} |\n'
open(p,'w',encoding='utf8',newline='').write(s); print(len(R),'decisions from',n)
