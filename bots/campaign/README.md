# Campaign steps

Recordings of Action Recorder placed here (subfolders allowed) are chained into one **Campaign** bot per campaign.

File names: `<index>_<campaign>_<class or faction>_<name>.json`

| Part | Meaning |
| --- | --- |
| index | Position of the step, steps are played in index order (`0001`, `0002`...) |
| campaign | `Prophecies`, `Factions`, `Nightfall`, `EotN`, or any other word: one Campaign bot each |
| class or faction | `All` (or left out) for every class, a profession (`Warrior`...`Dervish`), a faction (`Kurzick`, `Luxon`), or both (`Warrior-Kurzick`) |
| name | Free text, shown in the list of steps |

Several files can share an index: each character plays the one made for its class and faction, else the one for every class,
and skips the step when there is none.

Each step is played exactly as it was recorded: the Action Playback settings are not used.

Progress is kept for each character in `conf/campaign_progress.ini`: the steps it completed (shown with a checkmark, by file name)
and the step to resume from. Renaming a step file loses its checkmark. **Clear checkmarks** forgets the character's progress in the campaign.

## Written steps

A step can also be written by hand: the file says what to do and the bot finds the way, fighting the foes it meets.
All steps of EotN (`0001` to `0029`) are made this way. Same file names, same progress.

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

Two more keys, beside `start` and `actions`:

| Key | Meaning |
| --- | --- |
| `optional` | true: some characters do not get this quest, such as those from another campaign. The step is left out, without a checkmark, if its first talk does nothing and the quest is not in the log |
| `needs` | Heroes that the quest wants in the party, such as `["Koss"]`. The step fails at once if one of them is not in the team |

## Steps that another bot plays

A mission has a bot of its own in `bots/missions`. The step only names it, and is played in normal mode, with up to 3 tries:

```json
{
	"format": "BotsHub campaign step",
	"version": 1,
	"name": "Chahbek Village",
	"note": "Mission",
	"bot": "../missions/nightfall/chahbek_village.json"
}
```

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
| `route` | Go to the points, fighting on the way | `points`; `clear`: also kill the foes this close to each point; `loot`: model of an item to pick up |
| `run` | Same without fighting | `points`; `flag`: true to send the heroes ahead |
| `exit` | Leave the map | `at`, `map`: where it leads |
| `wait_map` | Wait to be in a map (mission start or end) | `map`, `seconds` |
| `travel` | Travel to an outpost | `map` |
| `talk` | Talk to the NPC nearest to a point, or of a model | `at` and/or `model`, `dialogs`: the answers, see `docs/bot-format.md`; `expect`: `"bundle"` when it gives something to carry, `"cinematic"` when it starts one |
| `use` | Use a lever, gate or chest | `at` |
| `loot` | Pick up an item | `model`, `seconds` |
| `drop` | Drop what is carried | |
| `wait` | Wait, fighting back | `seconds` |
| `hold` | Stay around a point and kill the foes near it | `at`, `radius`, `seconds`; `quiet`: done after this many seconds without foes |
| `flag`, `unflag` | Flag heroes, all or some | `at`, `heroes` |
| `kneel` | Kneel where the player stands, for quests that wait for it | |
| `follow` | Follow an NPC until near a point | `model`, `until`, `radius`, `range`, `seconds` |
| `skill`, `bear`, `blast`, `golem_bomb`, `keg_boss` | Special parts of EotN missions | see the EotN steps |

Keys for every action: `note` (shown in the console), `optional` (true: the step goes on when it fails), and `here` (a map ID:
when the character is in that map as the step starts, it starts with this action).
