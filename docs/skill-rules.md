# Rules for skills

In a fight the engine looks at the game before each skill, and uses the skill with the highest priority of all that can be used
now. When a skill can be used is in the JSON files of the folder `skills`, next to `bots`. They are read again at each start of a
bot, so a change needs no new program.

| File | Content |
|---|---|
| `skills/common.json` | What holds for whole types of skills, and the skills without a profession |
| `skills/assassin.json` | The skills of one profession. One file for each |
| `skills/builds/*.json` | Your own changes for skill bars with certain skills. Can be left out |

The files are used if a skill of a profession on the bar has a rule. Otherwise the skills are used from 1 to 8, as before. So far
only the assassin has a file. Skills without a rule on a bar that has some are used on the foe when nothing else can be used.
Python bots do not use the rules yet.

There are no combos in the files. Each attack says which combo point it needs, and the engine reads from the game which one is on
the foe. An attack that missed gives none, so the attack that needs it simply does not come.

## A file

```json
{
	"format": "Rust4GW skills",
	"version": 1,
	"profession": "assassin",
	"skills": {
		"Jagged Strike":       {"type": "lead"},
		"Fox Fangs":           {"type": "off_hand", "requires": {"combo": "lead"}, "unblockable": true},
		"Death Blossom":       {"type": "dual", "requires": {"combo": "off_hand"}},
		"Moebius Strike":      {"type": "off_hand", "requires": {"combo": "dual"}},
		"Black Spider Strike": {"type": "off_hand", "requires": {"target": "hexed"}}
	}
}
```

`common.json` has no `profession`, but `types`: rules for all skills of a type. That is where attacks are forbidden while the player
is blind. `attack` holds for `lead`, `off_hand` and `dual` too. What a skill says itself comes on top, and `null` takes something out.

A mistake is shown in the log at the start of a bot. It only leaves out the rule it is in.

## Fields of a skill

| Field | Meaning | Left out |
|---|---|---|
| `type` | `lead`, `off_hand`, `dual`, `attack`, `spell`, `hex`, `enchantment`, `stance`, `signet`, `shout`, `skill` | needed |
| `use` | `false`: never used by the engine | `true` |
| `target` | `foe` (the one attacked), `any_foe` (the nearest that fits), `most_grouped_foe`, `self`, `ally` (lowest health), `other_ally`, `dead_ally` | `self` for enchantments and stances, otherwise `foe` |
| `priority` | The highest one is used. If equal: the one not used for longest | from `types`, or 50 |
| `requires` | All of these conditions have to be true | nothing |
| `forbids` | None of these may be true | nothing |
| `prefer_when`, `prefer_by` | If all are true, the priority is so much higher | 25 |
| `range` | Only on targets this close: a number, `half`, or a name such as `earshot`. Without it the player walks up | |
| `unblockable` | A foe cannot block it | `false` |
| `counts_as` | The combo point it gives, if its type does not give one | |
| `keep_up` | Not used again while its effect is on the player | `true` for enchantments and stances on the player |
| `waits_for_combo` | Seconds. It is held back if a skill that needs the combo point on the foe is ready within that time | 0 |
| `free_with` | Costs no energy while these effects are on the player | |
| `note` | For you | |

## Conditions

| Condition | Meaning |
|---|---|
| `combo` | The combo point on the target: `none`, `lead`, `off_hand`, `dual`, or a list of them |
| `self`, `target` | One state or a list. For both: `enchanted`, `hexed`, `conditioned`, `bleeding`, `poisoned`, `deep_wound`, `knocked_down`, `moving`, `casting` |
| | Only `self`: `blind`, `crippled`, `dazed`, `weakness`, `burning`, `disease` |
| | Only `target`: `boss`, `blocking` |
| `self_has` | Effects of these skills are on the player |
| `self_health_below`, `self_health_above`, `target_health_below`, `target_health_above` | Parts of 1 |
| `self_energy_below`, `self_energy_above` | Points |
| `target_farther_than`, `target_closer_than` | Distances, as in `range` |
| `foes_near_self`, `foes_near_target` | At least so many foes are nearby |

What cannot be seen:

- Which hex or enchantment a foe has, only that it has one. The same for conditions without a name above.
- Whether a foe is blocking. The engine takes it to be `blocking` for 8 seconds after an attack that can be blocked gave no combo
  point although the player was not blind. Attacks that can be blocked then count 25 less.

## A build

```json
{
	"format": "Rust4GW build",
	"version": 1,
	"name": "Moebius and Death Blossom",
	"when": ["Moebius Strike", "Death Blossom"],
	"skills": {
		"Moebius Strike": {"priority": 80, "prefer_when": null}
	}
}
```

It is used when all skills in `when` are on the bar, and changes only the fields it names. If several fit, the one with the longest
`when` is used.

## In the log

At the start there is a line for each skill with its rule, and with the numbers the game itself has for its combo. With details
switched on there is a line for each skill used: its priority, the combo point and states of the foe, and the health and energy of the
player. If only the weapon is used, a line says why each skill was not.

## Where the rules come from

The types and requirements of the assassin skills are from the lists of skills in the
[Guild Wars Wiki](https://wiki.guildwars.com/wiki/Assassin_attack_chaining). The priorities are a first guess.
