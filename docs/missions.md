# Missions

A mission is more than a map full of foes: it has goals, gates that open, foes that come later or again and again, allies who have to
live, and an end. Two files describe one:

| File | For | What it says |
|---|---|---|
| `world/missions/NAME.json` | the simulated game | what happens in the mission, and when |
| `bots/missions/CAMPAIGN/NAME.json` | the bot, also in the real game | what the party has to do, see `bot-format.md` |

The foes, allies and doors that stand there from the beginning come from `world/world.db`, like those of every other map. So a mission has to be
recorded once before it can be simulated.

## Simulate one

```bash
cargo run -p mcp --release -- simulate "Imperial Sanctum"
cargo run -p mcp --release -- simulate "Zen Daijun" --runs 6 --team RECORDING
cargo run -p mcp --release -- simulate "Zen Daijun" --normal
```

It is played by the bot that the file of the mission names, or by the one of `--bot FILE`, such as a bot made from a recording. The result says when
each goal was reached, when each step happened, whether the mission was won, and the reward for that time.

| Mission | Mode | Simulated with the team of the recording | Recorded |
|---|---|---|---|
| Imperial Sanctum | hard | won in 60 of 60 runs, after about 2:07 | 1:51 |
| Imperial Sanctum | normal | won in 60 of 60 runs, after about 1:32 | 1:21 |
| Unwaking Waters | hard | won in 58 of 60 runs, after about 2:54 | 2:49 |
| Unwaking Waters | normal | won in 60 of 60 runs, after about 2:49, and 4:52 to 6:26 if Kuunavang gets away | 5:45, where she got away |
| Zen Daijun | hard | won in 146 of 150 runs, after about 7:35 | about 23:00, by hand and with every foe |
| Zen Daijun, with the team that the bot had there | hard | won in 59 of 60 runs, after about 7:56 | 8:45 |
| Zen Daijun | normal | won in 60 of 60 runs, after about 6:12 | not yet |
| Minister Cho's Estate | hard | won in 52 of 60 runs, after about 11:59 | 12:04 |
| Vizunah Square | hard | won in 49 of 60 runs, after about 22:29 | 23:15, and before that lost at the third place after 26:15 |
| Raisu Palace | hard | won in 314 of 400 runs, after about 13:25 | 12:04, by hand |
| Raisu Palace | normal | won in 59 of 60 runs, after about 10:52 | not yet |
| Tahnnakai Temple | hard | won in 82 of 100 runs, after about 14:48 | 12:14, by hand |
| Tahnnakai Temple | normal | won in 60 of 60 runs, after about 11:49 | not yet |
| Nahpui Quarter | hard | won in 60 of 60 runs, after about 11:52 | 13:44, by hand and on a longer way |
| Nahpui Quarter | normal | won in 60 of 60 runs, after about 10:01 | not yet |
| Sunjiang District | hard | won in 184 of 200 runs, after about 8:32 | 9:57, by hand and in another order |
| Sunjiang District | normal | won in 60 of 60 runs, after about 6:42 | not yet |
| Arborstone | hard | won in 252 of 260 runs, after about 11:40 | 12:36, by hand |
| Arborstone | normal | won in 60 of 60 runs, after about 10:09 | not yet |
| Boreas Seabed | hard | won in 194 of 200 runs, after about 6:22 | 6:40, by hand |
| Boreas Seabed | normal | won in 60 of 60 runs, after about 5:25 | not yet |
| Gyala Hatchery | hard | won in 100 of 100 runs, 95 with the Master's reward, after about 21:04 | 21:48, by hand, with the Master's reward |
| Gyala Hatchery | normal | won in 60 of 60 runs, all with the Master's reward, after about 20:15 | not yet |
| The Eternal Grove | hard | won in 59 of 60 runs, 57 with the Master's reward, after about 17:00 | 17:47 by the bot before 1250, and 16:36 by hand, both with the Expert's reward |
| The Eternal Grove | normal | won in 100 of 100 runs, 96 with the Master's reward, after about 16:59 | not yet |

The two recordings in normal mode are runs of the bot in the real game.

Zen Daijun with the team of the bot, Minister Cho's Estate, Vizunah Square and The Eternal Grove in hard mode were played again after decision
1264. The other rows are from before it, and can shift a little.

## The file of a mission

| Field | Meaning |
|---|---|
| `map`, `name` | The ID of the map in the database, and what the results call it |
| `sources` | Where everything in the file is from: the page of the wiki, the recording, and what is only a guess |
| `start`, `leads_to` | Where the party begins, and the map where it is after the mission |
| `master_below`, `expert_below` | The times in seconds for the rewards in hard mode |
| `in_normal_mode` | The same two for normal mode, if the wiki has others there |
| `lives` | Instead of these times, if the reward goes by how many live at the end: `{"who": ["NAME"], "master": 12, "expert": 6}`. It is the same in both modes |
| `bot` | The file of the bot that plays it |
| `open` | Planes of doors that a recording has seen closed but that are open when the party comes |
| `only_teams` | `true`: the foes of the database are left out, because the teams have them all |
| `teams_have_rivals` | `true`: foes of the teams fight each other if the database has them as rivals, like the Luxons and the Afflicted in The Eternal Grove |
| `come_later` | Recorded foes that are left out, because a team has them or only a cutscene showed them: `[{"at": [x, y], "within": 700, "model": 4135}]`. Without `model`, all who were first seen there |
| `groups` | A name for all recorded foes around a place, so that steps can name them together: `[{"name": "NAME", "at": [x, y], "within": 350}]` |
| `joining` | Allies who come along if the player asks them: `who`, at most how many (`most`), and what is said: `asks`, `says`, `accepts` and `declines`. Answers are `[132, "TEXT"]`, with their number in the game. An ally only takes the answer that it has just offered |
| `allies_follow` | `[600, 300]`: those who go along set out when the player is farther away than the first number, and stop when it is as close as the second. Once the player is 200 farther away than that, they leave a fight. Without it they set out at 1,000 |
| `clock_starts` | The step with which the time for the reward begins. Without it, it begins at once |
| `foes` | What is special about a foe: `never_dies` keeps one point of health, `stands` never leaves its place, `heeds_nobody` fights nobody, not even whoever hurts it, until a step has `wake` for it, `hears_nobody` is not brought into the fights of other groups and only begins one when it or its own group notices somebody, and `patrol` are the places where all with this name stop, one after the other and again from the first one. With `apart` all with this name stand where they are and are a group of their own, not with those the recording has them with. With `model` and `at` a foe of the database gets another name, if it stands within 300 of that place, or `within` another distance. `keeps_to_its_way` only goes where a step sends it, also in a fight, and fights from there. `without_pet` has no animal, although it has skills for one |
| `allies` | What is special about an ally: `waits` does not follow at first, `goes_along` follows from the beginning, `only_talks` is left out, `speed`, `health` and `health_in_hard_mode` if it has more than its level gives there, `only_for_itself` are skills that it uses on nobody else, and `never_uses` those that the wiki has for it but that it never used in recordings. `for_steps` are skills that it only uses when a step says so. `fights` describes one whom the database does not know, with `ranks_in_hard_mode` for those that differ there, and `level_in_hard_mode` if that differs, and `must_live` if its death ends the mission. With `"shoots_at_smoke": true` a Siege Turtle only shoots at a Smoke Canister within its range, and fights nobody. `gives` is what it hands to whoever talks to it: `{"name": "NAME", "is": "smoke_canister", "most": 3}`, with its `model` once somebody has recorded it. With `model` those of the database with this number get another name, and with `at` and `within` only those close to that place. `never_fights` does not fight back. `"returns": {"after": 5, "while_lives": "NAME"}` lives again at its first place so many seconds after each death, as long as somebody with that name lives. `minds_player` goes along when the player talks to it, and stays when the player does so again. `follows_hurt` goes with this speed to those who are hurt, to heal them, and fights nobody |
| `things` | What lies there to be carried in both hands, with `name`, `model`, `at` and `is`: `urn` for the Urn of Saint Viktor, `spear` for the Spear of Archemorus, or `bundle` for what does nothing. Nobody can take it before a step does `{"free": "its name"}`. With `"strikes_party": true`, as in Boreas Seabed, a spear that nobody has had yet strikes the party and its allies instead of foes: once enough have died near it, and every 30 s if somebody stays close to it although it could be taken |
| `teams` | Foes and allies who come only when a step says so. The levels of foes are those of hard mode. `or` has other line-ups that were recorded for the same group: one of all comes, by chance, and each time the group comes again it is the same one. A foe has its `model`, or its name in the wiki as `kind` if nobody has recorded it. With `rises_as` it has the plague, see `infected`. `allies` and `recorded` name allies and foes of the database who only come with this team, and `people` are those whom nobody fights, such as a freed soul. With `"alone": true` each foe of it is a group of its own, which brings nobody into its fights and is brought into none. With `"returns": {"after": 180, "within": 5000}` each foe stands at its place again so many seconds after each of its deaths, as soon as somebody of the party is this close to that place, and then gives no experience and no items |
| `never_the_same` | Lists of teams that have the same line-ups in the same order. No two of a list get the same one, like the bosses of Vizunah Square |
| `infected` | People with the plague: `{"name": "NAME", "model": 3866, "level": 20, "at": [x, y], "rises_as": {"model": 3906, "level": 26}}`. They do not fight, foes attack them, and 2 s after their death they are that foe at the same place. Several can have the same `name`. In `rises_as` a `name` is for the steps, and with `only_flees` it never fights |
| `people` | Those whom nobody fights, such as somebody to talk to: `{"name": "NAME", "model": 3292, "at": [x, y]}`. Those who walk have a `speed`, and `skills` are those that a step lets them use. In a team they come with it |
| `bells` | Something to use that calls allies: `{"at": [x, y], "calls": "TEAM", "comes_to": [x, y]}`. It does nothing while one of them lives |
| `steps` | What happens |

Speeds in steps are those of hard mode too. In normal mode everybody is slower, see below.

Places are `[x, y]`, or `[x, y, plane]` if the plane is not 0. An ally whose death ends the mission is in the table `ally_must_live` of the database.

### Steps

A step happens once: when everything in `needs` has been true, and `later` seconds after that. A step without `needs` counts from the beginning.
`"later": [98, 121]` is some time from 98 to 121 s, another one in every run, for what came at different times in the recordings.
With `"unless": "NAME"` it does not happen any more once the step with that name has.

| In `needs` | True when |
|---|---|
| `{"passed": 60}` | so many seconds have passed |
| `{"step": "NAME"}` | that step has happened |
| `{"joined": 2}` | so many allies have come along because the player asked them, see `joining` |
| `{"is_with": "Danika"}` | this one of them has, and is alive |
| `{"dead": "WHO"}` | all with this name, or of this team, have come and are dead |
| `{"below": {"who": "WHO", "health": 0.5}}` | one of them has less than this part of its health |
| `{"near": {"at": [x, y], "within": 1250}}` | somebody of the party is there |
| `{"there": {"who": "WHO", "at": [x, y], "within": 200}}` | one of them is there |
| `{"gone": "WHO"}` | none of them is alive, whether or not they have ever come |
| `{"clear": {"at": [x, y], "within": 1400}}` | no foe is alive this close to that place |
| `{"talked_to": "WHO"}` | the player has talked to one of the `people` |
| `{"taken": "THING"}` | the player has picked up one of the `things` |
| `{"has_used": {"who": "WHO", "skill": "NAME"}}` | one of the `people`, or an ally with this skill in `for_steps`, has used it to the end. If somebody stopped it, it begins again and does not count |
| `{"any": [...]}` | at least one of these is true |

| In `does` | What it does |
|---|---|
| `{"add_goal": "TEXT"}`, `{"reach_goal": "TEXT"}` | The goal appears in the log of the quest, or is done |
| `{"open": 19}`, `{"close": 19}` | A gate, by its plane |
| `{"come": "TEAM"}` | The team is there now |
| `{"refill": {"team": "TEAM", "every": 120, "most": 7}}`, `{"end_refill": "TEAM"}` | As many of the dead ones come again each time, until that ends |
| `{"come_again": {"team": "TEAM", "every": 20, "way": [...], "speed": 383}}` | The whole team comes now and every so often again, however many of it are alive, until `end_refill`. With a `way`, they run it as soon as they are there, and fight whom they meet |
| `{"end_ground": 1105}`, `{"begin_ground": 1103}` | The ground does not do this any more, or only does it from now on, by the number of its effect |
| `{"free": "THING"}` | The player can pick up one of the `things` from now on |
| `{"walk": {"who": "WHO", "way": [...], "speed": 383}}` | They go this way once, and fight whom they meet. Allies and `people` have their own speed, and `people` fight nobody. With `"wanders": true`, foes wander about at the end of it |
| `{"run": {"who": "WHO", "way": [...]}}` | Allies do the same, but fight nobody on the way |
| `{"wake": "WHO"}` | Foes who have heeded nobody notice others from now on |
| `{"use": {"who": "WHO", "skill": "NAME"}}` | One of the `people` uses one of its `skills`, or an ally one of `for_steps`, with the time that it takes in the game. What it does is up to a step with `has_used` |
| `{"fly": {"who": "WHO", "way": [...], "speed": 532}}` | The same in the air, over everything |
| `{"go_along": "WHO"}`, `{"leave": "WHO"}` | An ally follows the party from now on. Somebody is gone |
| `{"go_along_with": {"who": "WHO", "thing": "THING"}}` | An ally follows the player from now on, but only while the player carries this thing |
| `{"kill": "WHO"}`, `{"turn": "WHO"}` | They die where they are. Some of the `infected` become hostile while they still live |
| `{"befriend": "WHO"}` | Those foes who are still alive are allies from now on, and fight for the party where they are |
| `{"bring": [x, y, plane]}` | The whole party is there now, and its spirits and minions are gone |
| `{"bring_ahead": [x, y, plane]}` | The whole party is there now. Its spirits and minions stay where they are, and the minions come after it |
| `{"put": {"who": "WHO", "at": [x, y, plane]}}` | An ally is there now, as after a cutscene that leaves out its way |
| `"raise_party"` | The dead of the party stand up with all their health and energy, where they are. As long as such a step is still to come, the mission goes on without a living party |
| `{"cinematic": 4}` | A cutscene of so many seconds |
| `"win"`, `"fail"` | The end |

Every name is checked when the file is read, because a step that waits for somebody who does not exist would wait for ever.

## Normal mode

`--normal` plays any map or mission in normal mode. Almost everything was recorded in hard mode, so this is what a foe gets there:

| What | From where |
|---|---|
| Place and way | The recording of normal mode if it has as many foes as that of hard mode, or else that of hard mode |
| Level | The page of the map in the wiki, which has both levels of 99% of the recorded foes. Else its own page, or what most foes of that level have |
| Health | That of its level, with the same factor as in hard mode for bosses, Shiro and Kuunavang |
| Ranks | Its page in the wiki, or the usual ones of its level |
| Skills | Those that its page has for normal mode, and what was recorded in normal mode |
| Armor | Its page. That is the armor of normal mode |
| Speed | Without what hard mode adds: a third for walking, a half for attacks |
| Energy, recharge, casting | Without what hard mode changes. Bosses are as strong as in hard mode |

Two missions that were played in normal mode on 2026-12-26 had the same levels, health and speeds. Nobody knows in numbers how else foes behave there. The wiki only says that in hard mode they get out of
lasting damage sooner, stand further apart and flee longer: https://wiki.guildwars.com/wiki/Hard_mode. What the simulation has of this was measured in hard mode and is the same in both.

`mcp playable` lists the maps, missions and farms that can be simulated, as the build editor does.

A farm needs no file here: `mcp simulate Mantids --party FILE` plays `bots/farms/mantids.json` on its map, from the exit of its outpost, and only
the foes that it pulls count. It works for bots in JSON that begin with `leave_outpost`. The build editor writes the party.

A farm can go on through an exit to another map, and the simulation then plays that one too, as long as somebody has recorded all of its maps. An exit into
an outpost ends the run. On the next map all foes are there again, everybody is alive with full health and energy, and effects, minions and what somebody
carried are gone, while death penalty and morale stay ([Zoning](https://wiki.guildwars.com/wiki/Zoning), [Portal](https://wiki.guildwars.com/wiki/Portal)).
The wiki does not say what happens to skills that were recharging. Here they are ready.

## Add a mission

1. Record it, and bring the recording into the database (skill `update-world`).
2. Read its page in the wiki. The goals, the gates and what comes when are there. The wiki counts where the two disagree.
3. Write both files, and name in `sources` what is from where. `cargo test -p mcp missions` checks them.
4. Simulate it with the team of the recording, and compare the times of the steps.
5. Let the known teams play it for the [leaderboard of the missions](../tools/website/README.md#missions), and commit
   `tools/website/src/measured/missions.json`: `npm run measure -- --missions 217` in `tools/website`, with the number of its map.

## How the twelve play out

- **Imperial Sanctum**: walk to Shiro and kill him. Brother Mhenlo comes along and may die. Kuunavang only gives a skill.
- **Zen Daijun**: kill Yijo, Farmer Xeng Jo and Kana. Master Togo leads at first, waits for the party twice, and then
  follows. The mission is lost if he dies. A bell at the first shrine calls Zunraa, who comes along and cures of the Miasma. The bot rings it, walks past
  the foes who do not notice it, and stays near Togo.
- **Unwaking Waters**: the party and eight henchmen of the other faction follow the dragon Kuunavang down a spiral. Gates open when she has
  75, 50 and 25% of her health left. The guards of the next gate come again every two minutes until it opens. At 25% everybody is brought to the temple,
  where she is fought once more. If she is not killed in one go, she flies to the next gate six seconds after she has lost half of her health. The guards of
  each gate stand there with one of two line-ups, and set out once the party comes near.
- **Minister Cho's Estate**: Master Togo and Yijo Tahn go from one stop to the next and open a door at six of them. At the fourth door Togo only goes on
  once somebody of the party is at the tree. Before the square he lures the guards, who attack nobody until he is close to them. Behind it two pairs of guards
  patrol around a ruin in opposite directions. After the sixth door the two go on whenever the party is with them and no foe is near. Once the player talks to
  the minister, all foes who are left are gone, and the minister is one of the Afflicted.
- **Vizunah Square**: Master Togo leads from one square to the next, but at some places he stops until the player goes ahead or comes to him. At three
  squares Afflicted come in waves, two groups at once, and the next two as soon as one of them is dead. Then a boss comes, one of eight and never the same
  twice. The gate opens once the boss and all others are dead, so the bot waits for the gate and does not guess from the foes it sees whether a place is
  cleared. At the first square Mhenlo arrives with eight henchmen, who walk along from then on. Peasants on the way have the plague and are Afflicted
  after death. In 43 of the 58 lost runs Mhenlo or Master Togo died at the third square.
- **Raisu Palace**: the player asks two of six allies to come along, and each does one thing on the way. The bot takes Talon Silverwing, who closes
  the gates to the first two rooms with portals, and Danika, who closes the gate to the large room and opens a shorter way. 22 doors open and close on
  the way, each with a step of the mission. The last gate only opens once all bosses on the way are dead. Two assassins and a mesmer come out of
  each open portal every 20 s, for ever, so the bot runs over the bridge without fighting. Acid traps lie on the way to the
  last corridor. Master Togo and Mhenlo must live, and in 69 of the 86 lost runs Talon had not closed his gates, mostly because he had died. So the
  bot pulls two groups back into the first room there, and attacks the elementalists first.
- **Tahnnakai Temple**: a boss in each of the first seven rooms holds a soul. Once it is dead the soul appears, waits 4 s and walks to the door of the
  next room. When somebody of the party is there too it speaks, casts Passage to Tahnnakai for 3 s, and the door opens. Some doors have a second one
  behind them, which opens 1.1 s later. There are 10 minutes for the first soul and 4 more for each one that is free. In the last room only those on
  the island in the middle have to die, and Vizu is free. Master Togo and Mhenlo must live. The bot runs up to where the first foes notice it and
  back, so that they come a few at a time, and only then goes for the boss. When Master Togo or Mhenlo burns beside it, it leads them out of the fire
  (`lead_out`). 10 of the 18 lost runs ended in the last room.
- **Nahpui Quarter**: four Celestials, each with its own place, have to die, in any order. The party begins on an island with four portals, and the bot
  takes the left one, which brings everybody close to the Kirin. 0.9 s after the death of a Celestial its Essences stand all over the map, 57 or 58 of them.
  Each fights by itself, and comes again 3 minutes after its death if the party is back there. The bot kills the Kirin, the Turtle, the Dragon and then the
  Phoenix, which is the shortest way through all four. From the Dragon to the Phoenix it goes through the north and over a bridge that is only 150 wide. The
  wiki counts 29 foes there and 50 in the south, where the recording went, and the south takes about 1:45 longer in the simulation too. The mission is won 1 s
  after the last of the four has died.
- **Sunjiang District**: a Spirit of Portals holds each of four rifts and summons one of the Shiro'ken every 59 s. The bridge at the start comes down after
  30 s, and the door to the west opens 30 s after the death of the spirit in the south. Once all four spirits and their Shiro'ken are dead, a cutscene brings
  the party to four Constructs in the middle, and the mission is won with the last of them. Master Togo and Mhenlo must live. The ground before each spirit
  has something else: flames in the south, spikes in the east, poisoned water in the north and plates that daze in the west. The bot goes south, east, north
  and west. That way it does not wait for the door to the west and passes 11 to 14 foes less than the recording, which went south, west, north and east: in
  the simulation it is about a minute faster. It goes around Shiro, who stands in the middle until the end and cannot be hurt. Before the ten foes
  in the east it waits 6 s for the heroes and minions, attacks the Afflicted Monks first, and leads Master Togo and Mhenlo out of their Ray of Judgment
  (`lead_out`). 10 of the 16 lost runs ended there. The Spear of Archemorus and the Urn of Saint Viktor lie at the start. The wiki calls them "boosts only", and the
  bot leaves them there: all they do comes when they are put down, and no foe there is hurt as much by it as Zhu Hanuku in Boreas Seabed.
- **Arborstone**: Danika opens the door of the cathedral with a spell of 10 s, Blood of zu Heltzer, which foes can interrupt. Five groups of guardians
  stand around the Urn of Saint Viktor, and nobody can take it while one of them lives. Once it is taken a cutscene shuts Mhenlo out, the door closes, three
  ways out open, the stones in the cathedral wake up, and rocks fall on some stairs and bridges, and now and then anywhere. From then on Danika only follows
  whoever carries the urn. The Stone Judge stands before the last door. Its death makes her run there, even without the urn, and brings two Stone Crushers.
  The mission is won when she has opened that door with the same spell. Danika must live, and Mhenlo until he is shut out. So the urn has to be taken, but
  nobody has to have it in the end. The bot carries it all the way, because Danika would else stay where it was put down, and run 22,000 alone after the
  death of the Judge, which takes more than a minute. It takes the middle way out, as the recording did, and kills the Judge last. All 8 lost runs ended in the
  first two minutes, where up to ten foes come at once on the way down from the bridge.
- **Boreas Seabed**: the entrance opens after 39 s. Three clans of the Luxons then come out of their gates, each once the last one is dead: the Crab, the
  Serpent and the Turtle. A cutscene brings the party to the middle and raises its dead, the way to the east opens, and about 10 s later the Spear of
  Archemorus on its pedestal can be taken. It gets a level for every two deaths near it. Zhu Hanuku only comes once the five Kraken Spawn around his place
  are dead, and the party is moved 2,480 away from him then. The mission is won with his death. Nobody needs the spear for that. The bot takes it all the
  same, and leaves foes alone that are not in the way. It puts the spear down beside Zhu Hanuku, which takes 1,900 of his 6,720 points at the fifth level,
  takes the new one and puts it down again, for 450 each time. So he dies in about 10 s instead of 25 s, and the mission is won 8 s earlier than without
  the spear. All 6 lost runs ended against the Turtle clan, most of all through Argo, so the bot attacks Argo first. Around the place of Zhu Hanuku it
  kills everybody: when it left those alone that did not come near, one of the five sometimes lived, and he never came.
- **Gyala Hatchery**: Argo, Petras, Endre, three Siege Turtles and five Young Turtles walk from the hatchery to the Leviathan Pits. They set out about 39 s
  after somebody has come close to Argo, and stop at five places. Kurzicks and their Juggernauts attack them at each, from several sides at once, and the
  death of one group brings the next. 9 s after the last one the caravan goes on. At the gate a cutscene brings everybody to the other side, six Kurzicks
  who survived ask for help, and five groups of Afflicted come. The mission is won 4 s after the last of them. Time does not count: the reward is the
  Master's with all five Young Turtles, the Expert's with two to four and the Standard one with a single one. So the bot goes where the Young Turtles go and
  stands beside them while they stand (`guard` with `leads`), and attacks the Juggernauts first. Without
  `leads` it goes ahead and waits for them there, so the next foes come while it is not with them: then 17 of 20 runs were won, and only 10 with the
  Master's reward. The Siege Turtles only shoot at a Smoke Canister. Petras has three, and the bot leaves them with Petras, see below.
- **The Eternal Grove**: 12 Tree Singers stand at three trees between a northern and a southern gate. Luxons come to both gates, and six Siege
  Turtles shoot at the trees from the hills in the west, south, north, south, north and west. Once the two in the west and their Rangers are dead, a cutscene
  brings the party to the middle, the Luxons who still live help, and five groups of Afflicted come. The mission is won with the last of them, and lost when
  all Tree Singers are dead. Time does not count: the reward is the Master's with all 12 alive, the Expert's with 6 to 11 and the Standard one with fewer.
  So the bot has an action of its own, `defend`: heroes 1, 4, 5 and 6 stay at the northern gate while the player fights at the southern one with the others
  and goes to each Siege Turtle as soon as it comes. When one is in the north, the two change sides until it is dead, as the wiki advises. Against the
  Afflicted everybody is between the trees, heroes 4 and 7 a bit further north. In its first run in the game the bot got the Expert's reward with 10 Tree
  Singers: it waited on the roots of a tree, where the player did not stop but ran back and forth, see 1198 and 1250 in the decisions. With everybody together from the beginning none of 16 runs got the Master's reward. The bot leaves the
  Juggernauts at their trees: following the player, as the wiki suggests, 16 of 32 runs got the Master's reward, and without it 24. When the player dies
  at a far Siege Turtle, where it sometimes meets two groups of Luxons at once, the heroes at the gate leave it to revive the player. Of the 9 lost runs in hard
  mode the whole party died in 3 against the Luxons and in 6 against the first two groups of Afflicted.

## What is still missing

- In Raisu Palace, where the parts of Argo, Nika, Cynn and Panaku begin, and what comes out of the first portals without Talon Silverwing, are
  guesses. Only Talon and Danika were recorded that far. Its `sources` name them all.
- In Tahnnakai Temple, from how far away a soul sees the party and speaks, when Master Togo and Mhenlo come along, and why four rangers on the rim of the
  last room run to the middle, are guesses. Its `sources` name them.
- In Nahpui Quarter, where exactly the other three portals of the first island lead to. The wiki only says near which Celestial. `mcp arrivals` does not tell: it
  does not have the place of the left one either, and its two other points of the mission lie on ground from which no way leads to the four. By the length of
  the ways, a beginning at the Turtle or the Dragon is at least 6,000 longer, and only the right portal, to the Phoenix, could be as good: the same way
  backwards. It can only be faster if it brings the party closer to the Phoenix than the 7,400 that the left one leaves to the Kirin. The places of the
  Essences of the Phoenix, and how close the party has to be for an Essence to come again, are guesses. Its `sources` name them.
- In Sunjiang District, that the cutscene needs the Shiro'ken of all four rifts dead, where four of the eight Constructs stand, and how far the poisoned
  water goes around the hill in the north, are guesses. Its `sources` and `ground_effect_place` name them.
- In Boreas Seabed, why the gate of the Turtle clan opens 15 s later than that of the Serpent clan, and when exactly the spear can be taken, here 10 s after
  the cutscene, are guesses. Its `sources` name them. That a new spear is there as soon as one is put down is from the wiki, and nobody has tried it with
  the bot.
- In Gyala Hatchery, how close somebody has to be to Argo, what brings each group of Afflicted, and that all foes run on to the middle of the caravan, are
  guesses. Its `sources` name them. Nobody has recorded a Smoke Canister. So its number in the game is not known, and without it the bot cannot put one down.
  How far the knock down of the Siege Turtles reaches, here 312, and how long it takes, here 2 s, are not known either.
- Of the Spear of Archemorus nobody has written down how long after it was put down it strikes, here 1 s, for how long it knocks down, here 2 s, how often
  it strikes a party that does not take it, here every 30 s, and what its levels 2 to 4 do to Zhu Hanuku. No recording has shown it being put down.
- In The Eternal Grove, why the third and the fourth group of Afflicted came 15 and 23 s later in the second recording, and that they can come at any time
  between, that the groups come with one of the recorded line-ups, and that normal mode has the same groups, are guesses. Its `sources` name them. The
  Kurzick soldiers have only the skills that they used in the two recordings. In both, the Luxon Soldiers at the northern gate died sooner than in the
  simulation, where they often hold it until the last group.
- In Arborstone, most foes and falling rocks on the ways out in the north and the south. Nobody has recorded these ways. With the foes that are known they
  are about 30 s faster in the simulation, and the wiki calls the one in the middle the most straightforward. When Danika sets out for the first door is a guess.
  Where Defiled Water and Stone Spores are, if the mission has them at all, is not known.
- In 1 of 400 simulated runs of Raisu Palace the fight with a monk in a doorway never ended: nobody hit it from where they stood, it
  healed itself, and the bot did not go nearer, because it was within its range already.
- The skill that Kuunavang gives, also in Raisu Palace, and the pet of the henchman Aurora.
- When Kuunavang flies to the second gate, if only the first is open, and where she is then, are guesses. No recording has shown it.
- Recordings do not say when a cutscene runs.
- When the peasants at the first place of Vizunah Square die is a guess. Its `sources` name the others.
- In Minister Cho's Estate it is not known whether Master Togo sees somebody at the tree who was there before he came to his door. Here he does not.
