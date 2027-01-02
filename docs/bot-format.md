# Bot file format

Proposal, part of the Rust port plan (`plan.md`). Written 2026-12-22, from what the AutoIt bots really use.

**Every bot has a JSON file.** It says what the bot is, what it needs, and then either lists `actions` or names a Python
`script`. The window can therefore show, check and set up every bot the same way, even without the Python module.

## What the AutoIt bots use

Number of files in `src/` of BotsHub that do each of these:

| What | Files | Field |
|---|---|---|
| Load a skill template | 59 | `player`, `party` |
| Switch between normal and hard mode | 54 | `mode` |
| Pick up items | 56 | `fight` |
| Use a hero's skill at the right moment | 31 | Python, or the `hero_skill` action |
| Add particular heroes | 27 | `party.heroes` |
| Change weapon set | 25 | `player.weapon_set`, `weapon` action |
| Flag heroes | 25 | `flag` action |
| Summoning stones | 25 | `use` |
| Open chests | 23 | `fight` |
| Consets | 22 | `use` |
| Show a title | 21 | `title` |
| Other consumables | 15 | `use` |
| Set hero behaviour (fight, guard, avoid) | 11 | `behaviour` |
| Switch off single hero skills | 6 | `disabled_skills` |

Each bot is also registered with a category, free inventory slots and an average duration, and some have variants.

## Three places for settings

| Place | Holds | Example |
|---|---|---|
| Bot file | What the bot needs to work | Profession, builds, route |
| Team file | Your own teams for 4, 6 and 8 players | Today's `conf/teams.json` |
| User settings | Your choices | District, loop, rendering off, which consumables may be used, loot |

A bot file never holds personal choices, so it can be shared. The user settings win, except where the bot says `required`.

## Fields

### About the bot

| Field | Needed | Meaning |
|---|---|---|
| `format`, `version` | yes | `"BotsHub bot"`, `1` |
| `name`, `category` | yes | Shown in the bot list |
| `description` | no | Advice for the user |
| `story` | no | For a mission of the story: `{"campaign": "Factions", "place": 2}`. The list has a group for each campaign, with its missions in this order, above the other bots of the category. The campaigns are `"Prophecies"`, `"Factions"`, `"Nightfall"` and `"Eye of the North"` |
| `gives` | no | What one farms with it, the main thing first, such as `["weapons", "nicholas"]`. The list has a group for each main thing, in this order: `"titles"`, `"weapons"`, `"armor"` for heroes, `"rare"` for ectos, shards and gems, `"materials"`, `"nicholas"` for the gifts of Nicholas the Traveler, `"tomes"`, `"chests"` and `"loot"` for gold and everything else. Searching finds a bot by all of them. The routes of the website have the same categories. Every bot of ours in the category Farms or Titles needs it |
| `duration` | yes | Average minutes for a run. Also used to notice a stuck run. Not needed for what is only listed, see `planned` |
| `max_duration` | no | Minutes before the run is given up. Default: twice `duration` |
| `record` | no | `true`: each run is recorded, also if the user has switched "Record each run" off. For bots whose result is the recording |
| `ends_with_death` | no | `true`: the run fails as soon as the player is dead. For farms where nobody can revive, so that the next run begins at once |
| `free_slots` | no | Empty inventory slots needed to start. Default: 5. With fewer, the bags are cleared first, as far as the user permits it. `0`: the bags are left alone |

### Before the run

| Field | Needed | Meaning |
|---|---|---|
| `start` | yes | Outpost, by name or map ID. `"here"`: where the player stands, see below |
| `mode` | no | `"hard"`, `"normal"`, or `"user"` (default) |
| `title` | no | Title to show, such as `"norn"` or `"lightbringer"` |
| `faction` | no | `"luxon"` or `"kurzick"`: hand in points before they reach the limit |
| `gold` | no | Gold to carry, for example for a blessing |
| `use` | no | Consumables, see below |

#### `"start": "here"`

For bots that work on any map. The bot begins where the player stands, in the mode that is set there, and leaves the player there
at the end. It never travels, not even to clear the bags: with too few `free_slots` it does not begin.

What needs an outpost is therefore a mistake in the file: a `mode` other than `"user"`, `faction`, `gold`, the action `resign`, and any `party.team` but `"keep"`, which has to be written down. A `build` or a party `size` is only checked, not
changed. A `script` is possible. It begins and ends where the player is, and `gw.travel.resign_and_return` needs the name of an
outpost there.

### `player`: what the character plays

A list, because one bot can support several professions. The entry for the character's profession is used.

| Field | Meaning |
|---|---|
| `profession` | Primary profession, or `"any"` |
| `build` | Skill template code. Left out: the build the character has |
| `weapon_set` | Weapon set 1 to 4 to start with |
| `equipment` | What to wear and hold, see below. Shown only, the bot cannot check it |

`equipment` is a text, or an object, which can be used for simulated fights too:

| Field | Meaning |
|---|---|
| `items` | List of weapons, shields and focuses, see below |
| `insignias` | One name for all armour, such as `"Blessed"`, or 5 for head, chest, hands, legs and feet |
| `runes` | Up to 5 names, such as `["Superior Vigor", "Minor Expertise"]` |
| `ranks` | Attributes to reach with runes and headgear: `{"Expertise": 14}`. The `build` has them without |
| `note` | Text for the rest |

Each of `items` has an `item`: `"weapon"`, `"one-handed weapon"`, `"axe"`, `"bow"`, `"daggers"`, `"hammer"`, `"scythe"`, `"spear"`,
`"staff"`, `"sword"`, `"wand"`, `"shield"`, `"focus"` or `"grim cesta"`. All else can be left out: `set` (weapon set 1 to 4), `energy`, `health`,
`enchanted_health` (while enchanted), `armor`, `armor_against` such as `{"piercing damage": 10}`, `longer_enchantments` in
percent, and `mods`, a list of texts such as `"zealous"`. Names of runes and insignias are checked, also whether the profession can wear them.

With no `player`, any profession and build will do. With a list that lacks the character's profession, the bot does not start.

### `party`: heroes

| Field | Meaning |
|---|---|
| `team` | `"user"` (default): your team for this party size. `"bot"`: the heroes below. `"none"`: alone. `"keep"`: the party as it is |
| `size` | Party size needed. Left out: any size the outpost allows |
| `required` | `true`: only works with these heroes. Otherwise your own team can play instead, also with `"keep"`: a switch on the page Build, for each bot. Orders to a hero then go to whoever has its place |
| `heroes` | List, in party order |
| `needs` | Names of heroes without whom the game lets nobody in, as for most missions of Nightfall: `["Koss"]`. Only with your own team: one who is not in it takes the last place. If one cannot join, the bot does not start |

Each hero:

| Field | Meaning |
|---|---|
| `hero` | Name, or a list of names in order of preference |
| `profession` | Any hero of this profession, such as a mercenary hero. Together with `hero`: used when the named one is missing |
| `build` | Skill template code. Left out: what the hero has |
| `behaviour` | `"fight"`, `"guard"` or `"avoid"` |
| `disabled_skills` | Skill slots the hero must not use by itself: `[1, 5]` or `"all"` |
| `with` | Only when the player has this profession |

The order matters: actions refer to heroes by their place, starting at 1. Heroes that `with` leaves out do not count. If a hero
does not join, the others keep their numbers.

### `use`: consumables

```json
"use": {"conset": "allowed", "summoning_stone": "allowed", "items": {"BIRTHDAY_CUPCAKE": "required"}}
```

`"allowed"`: used if the user settings permit it, and a conset only in hard mode. `"required"`: the bot does not start without
it, and uses it in any case.

`"morale": "allowed"` is for items against the death penalty, such as four-leaf clovers. The user permits them with all other
consumables. They are only for scripts, which use them with `gw.items.raise_morale`, and Powerstones of Courage with
`gw.items.use_powerstone`. In a bot with `actions` it is a mistake.

### `fight`: defaults for all actions

| Field | Default | Meaning |
|---|---|---|
| `range` | `1500` | Fight foes this close. A number, or a name such as `"earshot"` or `"spirit"` |
| `timeout` | `300` | Seconds before a fight is given up |
| `chase` | `false` | Follow foes that run away. Vanquishes need `true` |
| `call_target` | `true` | Call targets for the heroes |
| `flag_heroes` | `false` | Spread the heroes at the start of a fight |
| `approach_first` | `false` | Stop at the edge of the group before fighting |
| `lead_out` | `false` | Walk 500 away for 3 seconds when an ally who comes along, such as Master Togo, loses 8% of the health within 3 seconds beside the player. Allies stand in the fire until it is over, but they follow the player. For missions in which somebody has to live |
| `loot` | `true` | Pick up items, following the loot settings |
| `chests` | `true` | Open chests close to the way |

Any action can set these for itself.

### `variants`

Changes to a few fields, shown as a choice in the window. Today, Gemstones has 12 entries and SoO 8, mostly for
"no builds" or for the consumables used. "No builds" needs no variant any more: that is the team setting `"keep"`.

Fields inside of others are changed one by one, and lists are replaced as a whole. `format`, `version`, `category` and `variants`
cannot be changed. The window remembers the choice for each bot.

```json
"variants": [
	{"name": "Celerity", "use": {"items": {"ESSENCE_OF_CELERITY": "required"}}}
]
```

### `actions` or `script`

Exactly one of them, apart from the two exceptions below. `script` names a Python file next to the JSON file.

Missions are in the list even if no bot plays them yet. They have this instead, and cannot be started:

| Field | Meaning |
|---|---|
| `"planned": true` | No bot plays the mission yet. Whoever writes one replaces this by `actions` or `script`, and adds the `duration` |

`bots/auto/zaishen.json` has `zaishen` instead. It plays other bots, for the quests that the Zaishen have on a day:

| Field of `zaishen` | Needed | Meaning |
|---|---|---|
| `quests` | no | Which are played: `"mission"`, `"bounty"` and `"vanquish"`. Default: all. They are always played in this order |
| `missions` | yes | Folder with the bots of the missions, seen from that of the file. They are found by their `name`, which has to be that of the quest |
| `vanquish` | yes | The bot that clears an area. It has to start `"here"` and to have `actions`. It gets the way from an outpost, hard mode and the team of the user. For a bounty in such an area it gets [`hunt`](#hunt) instead of its actions, and the mode of the user |
| `bounties` | no | Bots for bosses in dungeons and elite areas: `[{"name": "Khabuus", "bot": "../missions/froggy.json"}]`. `name` is that of the bounty in the wiki. `variant` is the variant of the bot. `scroll` is the item that the way in uses up, such as `"FOW_SCROLL"`. If there are several for one bounty, the first one that the character can play counts |
| `scrolls` | no | `true`: bounties with a `scroll` are played too. Default: `false` |
| `other_town` | no | A second town with the signs and with Zehnchu, if the character cannot travel to `start` or if they are not found there |

`start` is the town with the signs. Which quest there is on which day is in `crates/gw-data/src/zaishen.txt`. Of each bot, everything else counts
as if the user had started it, such as its team and its `max_duration`.

## Actions

Already used by the campaign steps, and kept: `route`, `run`, `exit`, `wait_map`, `travel`, `talk`, `use`, `loot`, `drop`,
`wait`, `hold`, `flag`, `unflag`, `follow`, `kneel`, `quest`, and the special ones of Eye of the North (`skill`, `bear`, `blast`, `golem_bomb`,
`keg_boss`). Bots have them too, for its missions. New special cases are written in Python. Only for campaign steps are `second_profession`,
`learn` and `craft`.

`quest` follows the green marker of a quest, and `route`, `exit`, `talk`, `hold` and `loot` can do so with the key `marker`, see
[the campaign steps](../bots/campaign/README.md).

`run` goes to its points in straight lines, without fighting. Where the player gets stuck, it looks for a way around.

New:

| `do` | What it does | Keys |
|---|---|---|
| `walk_to` | Walk to another map, through all that lie between, see below. Also for campaign steps | `map` |
| `clear` | Go to a point and kill the foes around it | `at`, `range` |
| `sweep` | Search the whole map without a list of points, see below | `hunt`, `whole_map` |
| `hunt` | Go to a boss and kill it, see below | `quest`, `boss`, `at` |
| `enter_mission` | Press "Enter Mission" in the outpost of a mission, and wait until it begins | `map`, `timeout` |
| `mission` | Play a mission by its goals, see below | `goals`, `map`, `timeout` |
| `blessing` | Take the blessing of a shrine | `at`, `faction` |
| `check_vanquished` | The run fails if foes are left | |
| `weapon` | Change weapon set | `set` |
| `hero_skill` | A hero uses a skill once. With `after`, so many seconds from now, while the bot goes on, and nobody looks whether it worked | `hero`, `slot`, `target`, `after` |
| `behaviour` | Change hero behaviour | `heroes`, `behaviour` |
| `abandon` | Take a quest out of the log. Nothing happens if it is not there | `quest` |
| `buy` | Buy a basic material from the trader of the town, see below | `material`, `amount`, `gold` |
| `resign` | Give up and return to the outpost | |

For farms that pull foes together and kill them at once, see `bots/farms/mantids.json`. They do not fight back, and can be simulated with
`mcp simulate Mantids` and in the build editor:

| `do` | What it does | Keys |
|---|---|---|
| `leave_outpost` | Leave the outpost on foot, once through the area and `back`, so that the next runs begin at the exit. The run ends with resigning | `way`, `map`, `back` |
| `run_past` | Go straight past all foes. Where something is in the way, it goes on from there. With `heal`, the player uses a skill on the way whenever it has less than so many percent of its health and the skill is recharged | `points`, `precision`: this close is there, `heal`: `{"slot": 3, "below": 50}` |
| `run_among` | Go into the middle of the group of foes nearest to a point | `at`, `range` |
| `pull` | Go towards the foe that is nearest to the player, of those in `range` around `at`, until it has noticed the player. Fails if there is none | `at`, `range` |
| `use_skill` | The player uses a skill now. With `foe_near`, on the foe nearest to that point, and not at all if there is none. With `wait`, it waits up to so many seconds until the skill is recharged. With `force`, again and again until it has worked | `slot`, `foe_near`, `wait`, `force` |
| `pause` | Stand still, also while foes attack. With `while_foes_within`, only as long as a foe is that close. With `until_foes_within`, only until all foes in earshot are that close, for those that come together around the player | `seconds`, `while_foes_within`, `until_foes_within` |
| `open_chests` | Open the chests around, and pick up what falls out | `range` |

Changed for bots, but not in campaign steps:

| `do` | New key | Meaning |
|---|---|---|
| `loot` | no `model` | Pick up now all that the user's loot settings want, as far as the compass shows. For the chest at the end. The chest needs a moment: put a `wait` before it. With `rounds`, it goes to what still lies there and looks again, up to so many times |
| `loot` | `at` | Pick up the nearest item at this place, whatever it is: what came out of a chest, or what somebody dropped. With `model` too, only one of that kind. Waits up to `seconds` for it, 10 if it is left out |
| `talk` | `skip_if_done: true` | The talk is left out if the quest log shows that it is not needed: the quest is taken already, or there is no reward for it. Needs an answer with `take` or `reward`, see below |
| `exit` | `part: true` | The exit leads into another part of the map with the same ID, as in some dungeons. It has worked once the player is far away from the exit |
| `wait_map` | `mission: true` | Waits for the mission, not for the outpost with the same ID. Put it right after the talk that enters the mission: if nothing happens, that talk is had again |

In a bot with `story`, two actions are played as in a campaign step, because the mission depends on them: `exit` finds the way to the exit and
fights on it, and a `talk` that does nothing looks for a quest among what the NPC offers before it fails.

Changed for bots and campaign steps:

| `do` | New key | Meaning |
|---|---|---|
| `hold` | `until: {"model": 3129, "at": [x, y]}` | Done as soon as an NPC of this model stands within 150 of this place, such as somebody who leads the way in a mission. If it does not come, the bot goes on after `seconds` |
| `use` | `times: 2` | Uses it so many times, a second apart, where a lost command would matter and more than once does no harm |

A quest is a name such as `"MISSING_DAUGHTER"`, its name in the game such as `"Missing Daughter"`, or an ID.

### Answers to NPCs

A `talk` finds its NPC by `at` (the nearest to that point), by `model`, or by `name`: a part of the name, for somebody whose place is not
known, such as `{"do": "talk", "name": "Mhenlo"}`. Everybody in sight is looked at then, so a `route` has to lead near them first. Use it only
for names that are the same in every language of the game.

The key `dialogs` of `talk` is a list of answers, given one after the other. Also in campaign steps:

```
{"do": "talk", "at": [3747, -2174], "dialogs": ["I have a few questions.", {"take": "MISSING_DAUGHTER"}]}
```

| Answer | Meaning |
|---|---|
| `"I have a few questions."` | The text that the window of the game shows, in the language of the game. Capitals do not matter, and a part of it is enough if only one answer has it. The bot waits up to 4 s for it. If the NPC does not offer it, the log says what it offers instead |
| `{"take": quest}`, `{"reward": quest}` | Takes a quest, or its reward |
| `{"ask": quest}`, `{"ask_again": quest}`, `{"ask_for_reward": quest}`, `{"go_on": quest}` | The other steps of a quest: the questions before it is taken, once it is taken and before the reward, and the talks that belong to it |
| `"0x84"` or `132` | The number of the answer. It works in every language, and where texts cannot be read |

As with numbers, only the last answer has to be there: those before it may already be done. The texts of pages that somebody has opened during a
recording are in `world/world.db`, for example `SELECT npc.name, npc_offer.text FROM npc_offer JOIN npc_page ON npc_page.id = page
JOIN npc ON npc.id = npc`. The log of each run has them too.

### `walk_to`

```
{"do": "walk_to", "map": "BUKDEK_BYWAY"}
```

Goes through as few maps as possible, and fights on the way with the keys for fighting. Which exit leads where comes from
`crates/gw-data/src/connections.txt`: some 370 pairs of exits. NPCs that take the player along are not in it, so there is no way
from one continent to another. If an exit is closed or leads elsewhere, it looks for a way without it. `mcp way FROM TO` shows the
way that is planned.

### `sweep`

```
{"do": "sweep"}
{"do": "sweep", "whole_map": true}
{"do": "sweep", "hunt": false, "chests": false}
```

The bot finds its way on the walkable ground of the map. It plans a short way
through all ground that it has not seen, and plans again after each fight, until nothing is left.

- `hunt: true` (default): that way also leads to all foes that the compass has shown. Those up to 2,000 away are gone to first.
  Only in explorable areas. In hard mode it is done as soon as the area is vanquished. If foes are left once everything was seen,
  it goes near to all ground, because some appear only when somebody comes, and searches the map up to three times. After that it
  fails.
  If `world/world.db` has the places of at least 75% of the foes that the game counts in hard mode, it goes to these places first,
  and searches the rest of the map only if foes are left. Bots in Python and `whole_map` do not do that.
  In normal mode the game does not count foes, so it is done once the whole map was seen.
- `whole_map: true`: goes near to all ground from the beginning, and does not end before that, also after the last foe. Takes longer, up to five hours. Without `hunt` it changes nothing.
- `hunt: false`: only foes that come close are fought, and the map is walked through more thoroughly. Also in towns.
- The keys of `fight` count here too, such as `chests` and `loot`.
- Ground that cannot be reached is tried again twice and then left. That is no failure.
- After a wipe it waits for the shrine and goes on. It fails if that takes more than two minutes, and at the sixth wipe.
- It fails after three hours, or five with `whole_map`, or when `max_duration` of the bot is over.

It is not for campaign steps.

### `hunt`

```json
{"do": "hunt", "quest": "QUEST_ROTSCALE_ZAISHEN", "boss": "Rotscale", "at": [[14016, 1152]]}
```

The bot goes to the points of `at`, one after the other, and fights only who comes close on the way. Once it is there, or once the compass
shows a boss with the name `boss`, it goes to all foes and through the whole area like `sweep`. It is over as soon as the log shows that
`quest` is done. Then the bot still fights those who are close, and picks up what the boss has dropped.

- Only `quest` is needed. It has to be in the log already. Without `at`, the whole area is searched from the beginning.
- `boss` can be shorter than the name of the boss, such as "Verata" for Verata the Necromancer, or name two, such as "Harn and Maxine
  Coldstone". It is the English name: in another language the bot only goes by the points.
- It fails if the whole area was searched and the quest is not done. That is not tried again.

It is not for campaign steps.

### `mission`

```json
"start": "IMPERIAL_SANCTUM",
"actions": [
	{"do": "enter_mission", "map": "IMPERIAL_SANCTUM"},
	{"do": "mission", "here": "IMPERIAL_SANCTUM", "map": "DIVINE_PATH", "goals": [
		{"name": "Destroy Shiro", "way": [[5000, -1500]], "dead": [{"model": 4174}]}
	]}
]
```

The map of a mission often has the ID of its outpost. That is fine: `enter_mission` waits for the mission itself. If the bot has just travelled, or
changed the team, a build or the mode, it first waits until that was 10 s ago, because the game can time out otherwise. If the game goes back to the
outpost instead, it tries again, up to three times. It fails after 120 s if `timeout` says nothing else.

`mission` takes one goal after the other. It goes the `way` of the goal, on the walkable ground and around everything in between, and fights on the
way like `sweep`. `map` is where the player is once the mission is won, and only coming there is a success. A lost party is a failure, and so is
any other map. It has an hour, or the `timeout` in seconds.

| In a goal | Meaning |
|---|---|
| `name` | What the log says. Always needed |
| `way` | Points to go to, one after the other. If there is no way to one of them, the bot fights what is near and waits until a gate opens |
| `dead` | Reached when these foes are dead: `[{"model": 3831}]`. With `"at": [x, y]` only one that dies within 5,000 of there counts, for a model that several foes have |
| `below` | Reached when a foe has less health than this: `{"model": 4016, "percent": 75}` |
| `reach` | Reached when the player is at this place |
| `pass_others` | `true`: foes who are not named in the goal are left alone. The bot fights them only if they fight or if it comes so near that they notice it (1,010). Without it, all foes within a walk of 2,000 of the way are killed |
| `guard` | `{"model": 3129}`: somebody who goes along and has to live. The bot waits when it is more than 2,500 behind, and goes to foes who fight it, also with `pass_others`. While it waits for a gate, it stands within 300 of it. If that one does not come along, the bot goes back to it, the second time right up to it. If it still has not moved, the bot goes ahead, because it waits for something further on. If nothing happens for a minute while the bot waits ahead and does not see it, the bot goes back to it, and a minute later ahead again. As soon as it comes along, the bot turns round and goes on. Points of the `way` that it is already past are left out. Several can be of this kind, such as the five Young Turtles of Gyala Hatchery: foes who fight any of them are fought. With `"leads": true` it goes by itself and the bot goes along, and not the other way round: the bot goes where it goes and stands within 300 of it while it stands. Only after 20 s without a foe and without a step the bot goes on along the `way`, as it does without `leads` |
| `first` | `[{"model": 4179}]`: foes of these kinds are attacked before all others, once spells reach them (1,085). Without it, the bot chooses by itself, see [targeting.md](targeting.md). It holds for the fights on the way to this goal |
| `opener` | `{"model": 3258, "at": [x, y]}`: somebody who opens the door on the way once the party is close, such as a freed soul in Tahnnakai Temple. While no way leads on, the bot stands within 300 of it, and not of the one it guards. `at` is where the door is opened from: the bot waits there until that one is in sight. Without `at` it goes to the nearest one of this kind that it sees |
| `carry` | `{"model": 6104}`: something that the player carries in both hands, such as the Urn of Saint Viktor in Arborstone. The bot takes it as soon as it sees it, no foe is near and the game lets it, and again after it was dropped, for example by a death. `reach` only counts with it in the hands. With `"waits": 30` the bot stays beside it for at most so many seconds until it can be taken, and then goes on without it, and `reach` counts then too. Without `waits` it does not go on. With `"put_down_beside": {"model": 3148}` the bot goes right up to this foe, also in a fight, puts it down there and takes the new one, again and again. That is for the Spear of Archemorus, which hurts whoever is near when it is put down, Zhu Hanuku most of all |

- One of `dead`, `below` and `reach` is enough. A goal without them is only over when the mission is, so it can only be the last one.
- Foes named in `dead` and `below` are hunted, however far away the compass shows them, also those that fly and to which nobody can walk.
- A goal that was reached before its turn is left out.
- After the last goal the bot searches the rest of the map until the mission ends.
- Without `map` the action is done with its last goal, which then needs one of the three, and other actions follow.

`defend` keeps others alive who stay where they are, while foes come from several sides, such as the Tree Singers of The Eternal Grove:

```json
{
	"do": "defend",
	"who": [{"model": 3429}],
	"at": [7200, 6600],
	"radius": 1800,
	"guards": [{"at": [7250, 9050], "heroes": [1, 4, 5, 6]}],
	"hunt": [{"model": 3619}],
	"until": [{"model": 3905}],
	"seconds": 1500
}
```

| Field | Meaning |
|---|---|
| `who` | Who has to live, by model |
| `at` | Where the player waits with the other heroes while nobody comes |
| `radius` | Foes this close to one of them are fought. Without it, 2,500 |
| `guards` | Heroes at flags, who fight there on their own. The player only helps them once it has nothing else to do. When it has been dead for 10 s, they come to revive it, and go back then |
| `hunt` | Foes who strike from afar. The player goes to them wherever it has seen them, first to the one that came first. If that leads it to the place of the guards, they go to `at` until it is dead |
| `until` | Done as soon as one of these foes is in sight. Without it, the action ends with the map, or after `seconds`, which are 3,600 if it does not say |

When nobody has come for 20 s, the player also goes to foes who have stood still further away for so long. At the end all heroes come back. It is only for
bots, not for the steps of a quest.

Most missions want more than fights: talking to somebody, pulling a lever, carrying something. The normal actions do that, between `enter_mission`
and the end: `route`, `talk`, `use`, `loot`, `drop`, `hold`, `flag`, `defend`. The last action is then a `wait_map` for the map that the mission leads to.
A mission that ends earlier is won too, if it leads there. Once a mission is lost, for example because somebody died who had to live,
the run fails at once and the bot goes back to its outpost.

```json
{"do": "enter_mission", "map": "FORT_RANIK"},
{"do": "route", "here": "FORT_RANIK", "note": "To Siegemaster Lormar", "points": [[-4509, -28034], [-893, -9440]]},
{"do": "talk", "at": [-893, -9440]},
{"do": "wait_map", "map": "FRONTIER_GATE"}
```

A closed door needs no step of its own. `route` goes up to it and waits until it opens, for five minutes without a fight at most, and `mission`
waits for as long as its `timeout`. Both fight whoever comes meanwhile. So a `hold` or `wait` before a door is not needed, and the open door is what
says that a place is cleared: a time without foes can also be the pause before the next ones. Portals that stand on the map of a mission lead
nowhere, so ways go through them there. Everywhere else the bot stays 800 away from them. If several closed doors could lead to a point, `route` waits at the one
on the shortest way from where it stands.

Whether a mission can be won like that is seen in the simulation, see `missions.md`. It is not for campaign steps.

### `buy`

```
{"do": "buy", "material": "BONE", "amount": 2000, "gold": 40000}
```

This spends the user's gold, so everything in it is a limit:

- `amount`: buys until the character carries this many, with those it had before. A multiple of 10, as traders sell ten at a
  time.
- `gold`: the most that is spent. It is taken out of the storage chest, in several parts if it is more than the character can
  carry, and what is left of it goes back.
- Each purchase is checked before the next one. If the price is higher than what may still be spent, if there is no more gold,
  or if the bags have too little room, the run ends and is not repeated. What was bought until then is kept. For this reason it
  cannot be `optional`.
- If the character carries the whole amount at the beginning, nothing is bought, and a repeating bot stops.

It works in towns whose trader is known: Eye of the North, Embark Beach and the Wizard's Isle. With `free_slots: 0` the bags are
left alone before the run, so that nothing sells the materials again.

Keys for every action: `note`, `optional` and `here`, as in the campaign steps.

## Examples

Values that the AutoIt bot does not state are made up here.

### Vanquish, only JSON

```json
{
	"format": "BotsHub bot",
	"version": 1,
	"name": "Mount Qinkai",
	"category": "Titles",
	"gives": ["titles"],
	"description": "Needs a hero team that clears hard mode easily, and a build that can be played from skill 1 to 8.",
	"duration": 20,
	"free_slots": 10,
	"start": "ASPENWOOD_GATE_LUXON",
	"mode": "hard",
	"faction": "luxon",
	"use": {"conset": "allowed", "summoning_stone": "allowed"},
	"party": {"team": "user"},
	"fight": {"range": 1500, "chase": true},
	"actions": [
		{"do": "run", "points": [[-4268, 11628], [-5300, 13300]]},
		{"do": "exit", "at": [-5493, 13712], "map": "MOUNT_QINKAI"},
		{"do": "blessing", "at": [-8394, -9801], "faction": "luxon"},
		{"do": "clear", "note": "Yetis", "at": [-11400, -9000]},
		{"do": "clear", "note": "Leftovers", "at": [-12000, -3000], "range": "spirit"},
		{"do": "check_vanquished"}
	]
}
```

### Farm with fixed builds and a script

```json
{
	"format": "BotsHub bot",
	"version": 1,
	"name": "Warden",
	"category": "Farms",
	"gives": ["loot"],
	"duration": 3,
	"start": "ALTRUMM_RUINS",
	"mode": "user",
	"player": [
		{
			"profession": "warrior",
			"build": "OQMT844QZqe4ualIXsvgmcHUeAA",
			"weapon_set": 1,
			"equipment": "Sword and shield"
		}
	],
	"party": {
		"team": "bot",
		"required": true,
		"heroes": [
			{
				"hero": "General Morgahn",
				"profession": "paragon",
				"build": "OQijEqmMKODbe8O2Efjrx0bWMA",
				"behaviour": "avoid",
				"disabled_skills": "all"
			}
		]
	},
	"script": "warden.py"
}
```

## Record a bot by playing

The page "Record" of the window makes a bot of what you play by hand.

1. Go to the outpost where the bot should start, choose the character in the window, and press "Record".
2. Play. The page shows the steps so far.
3. Press "Stop recording", give it a name, and press "Save". The bot is in the list below "My bots".

The files are in `conf/bots`. Git ignores this folder, and it is kept when a new version is unpacked. To change a bot, open its file
in a text editor and press "Reload". "Delete" is on its page "Bot". A recording without a name is kept as "Recording 1" when the
window is closed.

| You | The bot |
|---|---|
| Walk in an outpost, or past foes without killing any | `run`, with only the points that are needed for the way |
| Walk in an area | `route` |
| Kill foes | `clear`, with their number in `note` |
| Go through an exit | `exit` |
| Travel, or go back to the outpost after a defeat | `travel`, `resign` |
| Talk to an NPC, take a quest, hand it in | `talk` with your answers, by their text or quest. An answer that leads to another map is followed by `wait_map` |
| Press "Enter Mission" | `enter_mission`. The end of the mission is a `wait_map` |
| Abandon a quest | `abandon` |
| Use something that stands there, such as a lever | `use` |
| Go to a chest | No step: chests stand somewhere else each time, and bots open those close to their way |
| Kill all foes of an area in hard mode | `check_vanquished` |

The bot fights with its own build and your team, and does not repeat your skills. Pauses are left out, and so is the way back
from a shrine after a death. A recording that begins outside of an outpost has `"start": "here"`.

A `note` that begins with `MISSING` marks a step that you have to look at. Until then the bot may wait there in vain. It is there for:

- Something that you took in your hands
- Quests, when your answers to NPCs could not be seen
- A way that you began at a shrine and not where you died

Not recorded at all: hero flags, items you use, weapon sets and titles. Names of characters and the chat are never written down.

## Checked before a run starts

- The file is valid: known fields, one of `actions` or `script`, map and item names that exist.
- Every template code can be read, and its profession matches the character or hero.
- The character's profession is supported, and has unlocked the outpost.
- The heroes are available, and the party is complete.
- Required consumables and free inventory slots are there.

Each problem is shown with the field it comes from. Nothing in the party is changed before the file itself is valid.

## Existing files

- Campaign steps (`"format": "BotsHub campaign step"`) keep working. They use your team, and have none of the new fields and actions.
  What they have instead, such as a step that is played by the bot of a mission, is in `bots/campaign/README.md`.
- `conf/teams.json` can be imported as it is. It holds personal teams and is not in git; its format is in `lib/Utils-Party.au3`.

## When each part is built

| Phase | Fields |
|---|---|
| 2 | About the bot, `start`, `mode`, `fight` without loot and chests, `party.team: "keep"`, the actions of Mount Qinkai, `resign`, `wait`, `travel` |
| 3 | `player`, `party`, `title`, `hero_skill`, `behaviour`, `weapon`, `use`, `faction`, `gold`, loot, chests, campaign actions |
| 4 | `script` |
| 5 | `variants`, and whatever the remaining bots turn out to need: `ends_with_death` and the actions of farms |
