# Campaign steps

Recordings of Action Recorder placed here (subfolders allowed) are chained into one **Campaign** bot per campaign.

File names: `<index>_<campaign>_<class or faction>_<name>.json`

| Part | Meaning |
| --- | --- |
| index | Position of the step, steps are played in index order (`0001`, `0002`...) |
| campaign | `Prophecies`, `Factions`, `Nightfall`, `EotN`, or any other word: one Campaign bot each |
| class or faction | `All` (or left out) for every class, a profession (`Warrior`...`Dervish`), a faction (`Kurzick`, `Luxon`), or both (`Warrior-Kurzick`) |
| name | Free text, shown in the list of steps |

The steps of Prophecies, Factions and Nightfall are numbered in tens, so that there is room for more between them. EotN has one way
to Boreal Station from Lion's Arch (`0000`) and one from Kaineng Center or Kamadan (`0001`). The second is left out when the first was played.

Several files can share an index: each character plays the one made for its class and faction, else the one for every class,
and skips the step when there is none.

Each step is played exactly as it was recorded: the Action Playback settings are not used.

Progress is kept for each character in `conf/campaign_progress.ini`: the steps it completed (shown with a checkmark, by file name)
and the step to resume from. Renaming a step file loses its checkmark. **Clear checkmarks** forgets the character's progress in the campaign.

## What the campaigns play

| Campaign | Quests and other steps | Missions by our bots | Left to the player |
| --- | --- | --- | --- |
| EotN | 19 | 11 | nothing |
| Nightfall | 73 | 17 | the choice of the second profession |
| Prophecies | 27 | 20 | the second profession, the way out of the first area, and the missions of the Crystal Desert |
| Factions | 50, on the roads of the Kurzicks and the Luxons | 13, all that there are | nothing |

- The places and answers of all but the 29 steps of the original come from Py4GW Reforged, and the order and names from the wiki.
  `apps/mcp/src/mission_ways.rs` tests that a party can walk to each place, where we have the ground of the map.
- The quests of Factions from "Looking For Trouble" on are from the wiki, with the places of the people from our own recordings. Where nobody
  has recorded a place, the steps follow the marker of the quest. None of them has been played in the game yet.
- Factions has the quests of the headmaster for each of its 8 classes, and Prophecies the first quests of its 6 classes.
- A character of another campaign does not get the first quests, see below. In Nightfall it begins with Battle Preparations, Securing
  Champion's Dawn and A Land of Heroes.
- Factions needs to know the side of the character from "Journey to House zu Heltzer" or "Journey to Cavalon" on.
- The choices are those of one way through the story: in Nightfall that of the Master of Whispers, where there are two.

## Two parts, and other stories between them

Prophecies, Factions and Nightfall have two parts. The first one is what only characters of that campaign play. It ends where ships go to the other
continents:

| Campaign | First part | Characters of other campaigns begin with |
| --- | --- | --- |
| Prophecies | up to Lion's Arch | the ship from Kaineng Center or the Consulate Docks, then Report to the White Mantle |
| Factions | up to Kaineng Center, with the gear and the quick heroes there | the ship from Lion's Arch or the Consulate Docks, then Welcome to Cantha |
| Nightfall | up to the Consulate Docks | the ship from Kaineng Center or Lion's Arch, then Battle Preparations |

On the page of the campaign you choose what comes after the first part: Eye of the North, the other campaigns, and the rest of this one. They are
played in this order: Eye of the North, Nightfall, Factions, Prophecies, and the rest of the campaign last. The first two give heroes. If you
choose nothing, the campaign goes on as if it had one part. Without the rest, it stops when everything else is done.

- Each campaign keeps its own progress. If you stop in the middle of Eye of the North and press start again, it goes on there.
- Eye of the North needs level 10. Until the character has it, the campaign itself goes on.
- If one of the other campaigns fails, the bot stops and tells you. It does not go on with the rest.
- A campaign that you start yourself finds out by itself that the character comes from elsewhere, and begins with the ship.
- The ships and the first quests of guests are from the wiki. Nobody has played these steps in the game yet.

A step that ends the first part looks like this. `home` is an outpost in which every character of the campaign has been and nobody else,
`guests_begin` is the index with which characters of other campaigns begin:

```json
{
	"format": "BotsHub campaign step",
	"version": 1,
	"name": "Other Stories",
	"first_part": {"name": "To Kaineng Center", "home": "SHING_JEA_MONASTERY_DEFAULT", "guests_begin": 211}
}
```

`"only_for": "natives"` or `"guests"` in any step says that only characters of the campaign play it, or only the others. And in place of `start` and
`actions`, a step can have several `ways`, each with its own `start`, `actions`, `optional` and `opens`. The first one is played that begins
in an outpost where the character has been.

## The party

The heroes of your own team for the size of the outpost come first. Where they leave places, henchmen of the outpost fill the party, first a
Monk and a Ritualist, then a Warrior, who stands in front, and an Elementalist. A Warrior, Assassin or Dervish stands in front itself and gets
the Elementalist sooner. With four or more heroes, a second Monk comes third. That is so for the missions too. Without a team the party stays as it is, and henchmen join it.

## Written steps

A step can also be written by hand: the file says what to do and the bot finds the way, fighting the foes it meets.
All quests in this folder are made this way. Same file names, same progress.

```json
{
	"format": "BotsHub campaign step",
	"version": 1,
	"name": "Travel to Sifhalla",
	"note": "Shown in the console when the step starts",
	"start": 644,
	"actions": [
		{"do": "exit", "at": [15193, -6387], "map": 548},
		{"do": "route", "note": "Through Norrhart Domains", "points": [[13337, -3869], [9827, 416]]}
	]
}
```

`start` is the map ID of the outpost the step starts in. If the character has not been there yet, the bot goes there on foot, as
`walk_to` does. That is also so for a `travel`. A step that fails, or whose party is sent back to town, starts over
(3 tries). Arriving in another outpost is remembered: the step goes on from there.

Points can be far away: the bot searches the way there on the walkable area of the map first. A `talk` or `use` whose place
cannot be reached fails, it is not tried from afar.

A `talk` that does nothing is done 3 times. Then the bot chooses what looks like a quest among the dialogs the NPC offers, the
quest of the step first. If that does nothing either the run is cancelled, because the quest cannot go on: the step is not
started over. An `optional` talk is left out instead.

More keys, beside `start` and `actions`:

| Key | Meaning |
| --- | --- |
| `optional` | true: some characters do not get this quest, such as those from another campaign. The step is left out, without a checkmark, if its first talk does nothing and the quest is not in the log. Talks that are `optional` themselves, such as blessings, do not count. It is also left out if the character has never been in its outpost and cannot go there on foot |
| `opens` | All that the step is for: the way to this outpost on foot. The step is left out if the character can travel there already |
| `needs` | Heroes that the quest wants in the party, such as `["Koss"]`. The step fails at once if one of them is not in the team |

## Steps that another bot plays

A mission has a bot of its own in `bots/missions`. The step only names it, and is played in normal mode, with up to 20 tries in two hours:

```json
{
	"format": "BotsHub campaign step",
	"version": 1,
	"name": "Chahbek Village",
	"note": "Mission",
	"bot": "../missions/nightfall/chahbek_village.json"
}
```

A `"start"` beside `"bot"` is another outpost to begin in than the one of the bot: Unwaking Waters has one for each side.

With `"until_points": 10000` the bot is played again and again, until the character has so many unspent faction points of its side. It
stops in the middle of a run as soon as there are enough, and the points of a lost run count too. This is for
"Befriending the Kurzicks" and "Befriending the Luxons". The bots are those of the vanquishes of Ferndale and Mount Qinkai, in normal mode and
with your own team. The points are not handed in, and the blessing is paid with the gold that the character carries.

That is so in all four campaigns, and a test checks that each mission with a bot is played by it. What is changed in the bot is changed in the
campaign too. Two missions of Eye of the North begin with the quest that leads to them: Blood Washes Blood and Against the Charr.

## A character that grows up

In Factions, a new character becomes stronger by itself:

- **Second profession:** the one that goes best with the first. `"as_second_class": 30` in a step plays what a character of that profession
  plays at step 30, which are the quests of its headmaster. Only after them Master Togo lets it choose the profession.
- **Skills:** the action `learn` buys what the build needs and the trainer has. Each skill costs a skill point, and more gold each time. Only the
  gold that the character carries is spent.
- **Build:** in each outpost the character gets the eight most important skills that it has learned, and its attribute points go to the
  attributes of these skills. If your own team has a build for the character and it has learned all skills of it, it plays that one.
- **Gear:** the action `craft` has armor and a weapon crafted in Shing Jea Monastery, Seitung Harbor and Kaineng Center, if they are better than what the
  character has. The gold for the crafter and for the materials comes from the storage chest, 30,000 at most for each visit, and what is left
  goes back. Materials in the storage chest are not touched. In Kaineng Center several crafters make armor that is equally good. The bot asks
  the traders for the prices and takes the cheapest. If the gold does not last, it begins with the chest piece and leaves out the last ones.

- **Bags:** a new character has 20 slots. Looting leaves six of them free for the rewards of quests and for gear, and full bags do not stop a mission.
  If the settings permit to sell, the bot sells in Kaineng Center while the character cannot travel to the Eye of the North.
- **Below level 20** the party rests for 20 to 40 seconds after each fight, and in missions it kills the foes beside the way too. A mission
  may take four times as long as its bot says, in place of twice. It draws foes back to where it came from, so that they come one group after
  the other.

**To Kaineng Center first:** there are the best armor and the quick heroes, so the side quests of Shing Jea Island are left out unless you want
them. Then:

- **Mercenary heroes:** Hayate in Kaineng Center lets those of your account come along. They only do if they are in your own team.
  They make the hard missions much easier: in the simulated game, quick heroes and henchmen lose every try of Tahnnakai Temple and Sunjiang
  District, and many of Raisu Palace. Two more heroes change that: a Necromancer with minions and a Ritualist with protective spirits.
- **Heroes of the Eye of the North story:** whoever plays it after the first part has Jora, Pyre and Livia too, and they come along. Xandra, a
  Ritualist, only joins after you have beaten her in the Norn Fighting Tournament in Gunnar's Hold, which no bot plays yet. With
  Livia, Xandra and Pyre next to the quick heroes, 9 of 12 simulated characters without mercenaries got through Tahnnakai Temple and 10 of 12
  through Sunjiang District. With Jora in place of Xandra, 1 of 8 got through Tahnnakai Temple.
- **Quick heroes:** from level 10 on, M.O.X. outside of Kaineng Center, and Ogden, Vekk and Gwen from the first three steps of the campaign
  EotN. That is tried after Welcome to Cantha, in Kaineng Center, and again after Vizunah Square for a character that is not at level 10
  before. If you do not own Eye of the North, or something goes wrong on the way, the story goes on with henchmen. The heroes get the builds
  of `crates/gw-json/src/campaign_heroes.json`. If your account does not have all skills of one, that hero keeps its own.
- The party is then: your own team as far as the character has its heroes, then the heroes of Eye of the North that have joined, then henchmen.

A step says with these keys that it is not for everybody:

| Key | The step is left out |
| --- | --- |
| `"only_with": "side_quests"` | unless the user wants side quests. Also `"mercenaries"` and `"quick_heroes"` |
| `"level": 10` | if the character is below this level |
| `"gives_heroes": ["Gwen"]` | if the character has all of them |

If a step with `only_with` fails, the story goes on without it. `"can_fail": true` says the same for other side quests.

`"of_campaign": {"name": "EotN", "last": 3}` in place of `actions` plays the steps of another campaign up to this index. They keep the
progress of that campaign, so that it goes on behind them if you play it later. If they fail, the story goes on, and they are tried again
at the next step of this kind. An `optional` step of them is left out if the character has never been to its outpost.

What the crafters want is in `crates/gw-json/src/gear.json`, from the wiki. Which skills are wanted is in `crates/gw-json/src/classes.json`, in their order on the bar. The number is how important each one is, 1 the most.

## Steps for the player

Where no bot plays the story yet, a step says so. The campaign stops there, names the quests, and goes on with the next step when the
player presses start again. It never gets a checkmark.

```json
{
	"format": "BotsHub campaign step",
	"version": 1,
	"name": "To Zen Daijun",
	"note": "No bot plays these quests yet",
	"by_hand": ["Looking For Trouble", "To the Rescue", "To Zen Daijun"]
}
```

With **Record the written steps** ticked on the Campaign panel, each written step also makes a normal recording while it is
played: only the NPC talks and dialogs that worked, without the tries that failed. It is saved in `conf/recordings` when the
step is complete, under the name of the step. Move it here to play the recording instead of the written step.

| `do` | What it does | Keys |
| --- | --- | --- |
| `route` | Go to the points, fighting on the way | `points`; `clear`: also kill the foes this close to each point; `loot`: model of an item to pick up, as many as lie there |
| `run` | Same without fighting | `points`; `flag`: true to send the heroes ahead |
| `exit` | Leave the map | `at`, `map`: where it leads |
| `wait_map` | Wait to be in a map (mission start or end) | `map`, `seconds` |
| `travel` | Travel to an outpost | `map` |
| `talk` | Talk to the NPC nearest to a point, of a model, or with a name | `at` and/or `model`, or `name`: a part of the name; `dialogs`: the answers, see `docs/bot-format.md`; `expect`: `"bundle"` when it gives something to carry, `"cinematic"` when it starts one |
| `use` | Use a lever, gate or chest | `at` |
| `loot` | Pick up an item | `model`, `seconds` |
| `drop` | Drop what is carried | |
| `wait` | Wait, fighting back | `seconds` |
| `hold` | Stay around a point and kill the foes near it | `at`, `radius`, `seconds`; `quiet`: done after this many seconds without foes |
| `quest` | Follow the green marker of a quest until its reward can be had: talk to whoever stands there about the quest, take the exit, or kill the foes around. Goes on from wherever the quest is, also through several maps | `quest`; `until`: a map in which the action ends, if the quest is not done before; `radius`: foes this close to the marker are killed; `seconds`: 900 if left out |
| `second_profession` | Choose the second profession, if the character has none. Only in steps | `at`: who is asked for it; `quest`: what is done with it; `answers`: the answer for each profession, such as `{"monk": "0x813D0D"}` |
| `learn` | Buy skills for the build of the character from a trainer, see below. Only in steps | `at` |
| `craft` | Have armor and weapons crafted that are better than those of the character, see below. Only in steps, in Shing Jea Monastery, Seitung Harbor and Kaineng Center | |
| `flag`, `unflag` | Flag heroes, all or some | `at`, `heroes` |
| `kneel` | Kneel where the player stands, for quests that wait for it | |
| `follow` | Follow an NPC until near a point | `model`, `until`, `radius`, `range`, `seconds` |
| `skill`, `bear`, `blast`, `golem_bomb`, `keg_boss` | Special parts of Eye of the North | see its missions in `bots/missions`, and Heart of the Shiverpeaks here |

Keys for every action: `note` (shown in the console), `optional` (true: the step goes on when it fails), and `here` (a map ID:
when the character is in that map as the step starts, it starts with this action).

`route`, `exit`, `talk`, `hold` and `loot` can have `marker` too: the name of a quest. Their place is then where the game points to for this quest, at the
moment the action begins. It is for places that nobody has recorded, and for people who do not always stand in the same place. Without
`at` or `points` the action fails if there is no marker, with them that place is the one to go to then.
