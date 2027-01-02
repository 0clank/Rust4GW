# Rules for skills

In a fight the engine looks at the game before each skill, and uses the skill with the highest priority of all that can be used
now. When a skill can be used is in the JSON files of the folder `skills`, next to `bots`. They are read again at each start of a
bot, so a change needs no new program.

| File | Content |
|---|---|
| `skills/common.json` | What holds for whole types of skills, and the skills without a profession |
| `skills/assassin.json` | The skills of one profession. One file for each |
| `skills/builds/*.json` | Changes for skill bars with certain skills, also your own. Can be left out. Three come with the program, for the healer with Light of Deliverance, the touch ranger and the paragon with Anthem of Fury of the [build editor](../tools/build-editor/README.md) |

All ten professions have a file. It is used if a skill of a profession on the bar has a rule, or if every skill on it has one, like
on the bar that Ursan Blessing gives. Otherwise the skills are used from 1 to 8, as before. Skills without a rule on a bar that has some are used on the foe when nothing else can be used.
Python bots do not use the rules yet.

There are no combos in the files. Each attack says which combo point it needs, and the engine reads from the game which one is on
the foe. An attack that missed gives none, so the attack that needs it simply does not come.

## Healing

A healing spell is a skill whose target is an `ally`, and that needs somebody with little health:

```json
"Word of Healing": {
	"type": "spell", "target": "ally", "priority": 86,
	"requires": {"target_health_below": 0.8}, "prefer_when": {"target_health_below": 0.5}, "prefer_by": 8
},
"Heal Party": {
	"type": "spell", "target": "self", "priority": 86,
	"requires": {"allies": {"count": 3, "health_below": 0.7, "range": "compass"}}
}
```

- The one with the lowest health that fits is healed. Nobody who needs nothing is, so with `target_health_below` you choose how much
  is wasted: lower for large heals, higher for small ones.
- Heals have a priority from 80 to 97, damage about 50 to 70. So damage is only done when nobody needs help.
- Effects on others cannot be seen. `again_after` keeps an enchantment from being given twice.
- After a fight the party is healed and freed of hexes and conditions for up to 20 seconds, or until foes come. Enchantments and
  weapon spells are not used for that. Between two fights, while the player walks, nobody is healed.
- What the heroes are about to heal cannot be seen, so sometimes two heal the same one.

## Reviving

A skill whose target is a `dead_ally` revives. In a fight it is used by its priority on the nearest dead within the range of spells.
When no foe is near, in a fight just won or on the way:

- The player goes back to dead allies up to 2500 away, revives them, and then returns to where it was.
- If it has no such skill, it still goes there and waits, so that a hero or a henchman can do it. The skills of henchmen cannot be
  read, so they are taken to be able to.
- If nobody was revived for 30 seconds, the party goes on without the dead. If nobody has a skill for it, nobody waits.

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
| `type` | `lead`, `off_hand`, `dual`, `attack`, `spell`, `hex`, `enchantment`, `stance`, `signet`, `shout`, `chant`, `echo`, `preparation`, `glyph`, `form`, `trap`, `ward`, `well`, `spirit` (rituals), `weapon_spell`, `item_spell`, `pet_attack`, `skill`. Only one stance, preparation, glyph, form and item spell is active at a time, but one that needs a `self_health_below` ends one that does not | needed |
| `use` | `false`: never used by the engine | `true` |
| `target` | `foe` (the one attacked), `any_foe` (the one attacked, or else the nearest that fits), `most_grouped_foe`, `self`, `ally` (lowest health), `other_ally`, `front_ally` (closest to the foe), `dead_ally` | `self` for what stays on or around the player, `front_ally` for weapon spells, otherwise `foe` |
| `priority` | The highest one is used. If equal: the one not used for longest | from `types`, or 50 |
| `requires` | All of these conditions have to be true | nothing |
| `requires_any` | A list of conditions. All of at least one of them have to be true, on top of `requires` | nothing |
| `forbids` | None of these may be true | nothing |
| `prefer_when`, `prefer_by` | If all are true, the priority is so much higher | 25 |
| `range` | Only on targets this close: a number, `half`, or a name such as `earshot`. Without it the player walks up | |
| `unblockable` | A foe cannot block it | `false` |
| `counts_as` | The combo point it gives, if its type does not give one | |
| `keep_up` | Not used again while its effect is on the player | `true` for what stays on the player |
| `again_after` | Not used again on the same target for so many seconds | 0, for spirits 25 |
| `spreads` | It reaches foes this close to the target too, so `again_after` counts for them as well: a number or a name such as `nearby` | only the target |
| `makes_spirits` | It makes spirits, and is not used again while they stand: see below | `true` for `spirit` |
| `spirit_reach` | How far its spirits help or attack: a number or a name such as `spirit`. Without a foe that close to them they are called or made again | 1498, the range of a longbow |
| `waits_for_combo` | Seconds. It is held back if a skill that needs the combo point on the foe is ready within that time | 0 |
| `before_fight` | Used on the way as soon as foes are near: `no`, `also`, or `only`, which is not used in the fight. See below | `also` for enchantments, forms, preparations and glyphs that are kept up, otherwise `no` |
| `primes` | It makes the next skill better, such as a glyph, so it waits for one that is worth it: see below | |
| `close` | It does something only to foes next to the player: see "Casters that go close" | `false` |
| `free_with` | Costs no energy while these effects are on the player | |
| `cheaper` | Other skills cost less while its effect is on the player: see "What a skill costs" | |
| `drop_when` | Only for `item_spell`: the ashes are dropped as soon as all of these conditions are true, or all of one in a list of them. See "Ashes in the hands" | they are held until their time is over |
| `note` | For you | |

## Conditions

| Condition | Meaning |
|---|---|
| `combo` | The combo point on the target: `none`, `lead`, `off_hand`, `dual`, or a list of them |
| `self`, `target` | One state or a list. For both: `enchanted`, `hexed`, `conditioned`, `bleeding`, `poisoned`, `deep_wound`, `knocked_down`, `moving`, `casting`, `casting_spell` (a spell or a chant, for interrupts that stop nothing else), `attacking` (strikes or shoots, so also from afar) |
| | Only `self`: `blind`, `crippled`, `dazed`, `weakness`, `burning`, `disease`, `holding` (the ashes of an item spell) |
| | Only `target`: `boss`, `blocking`, `caster` and `martial` (by its first profession, and the player also with attack skills on the bar) |
| `self_has` | Effects of these skills are on the player |
| `self_health_below`, `self_health_above`, `target_health_below`, `target_health_above` | Parts of 1 |
| `self_energy_below`, `self_energy_above` | Points |
| `target_dies_within`, `target_lives_for` | Seconds until the target will be dead, as the engine guesses it: at most, or at least so many |
| `target_farther_than`, `target_closer_than` | Distances, as in `range` |
| `foes_near_self`, `foes_near_target` | At least so many foes are nearby |
| `allies` | At least `count` of the party, with the player, are in need: `health_below`, `is` (a state) and `range` |
| `dead_allies` | At least so many of the party are dead |
| `own_spirits` | At least `count` of the spirits that the player has made: `health_below`, and `out_of_reach: true` for those without any foe within their `spirit_reach`, while the player is that close to its foe and not next to them |
| `foes_near_corpse` | At least so many foes are nearby the corpse that is the nearest one to the target. For what explodes there |
| `ready` | None of these skills recharges: a name or a list |
| `recharging` | At least `count` of these `skills` recharge |
| `corpses_near`, `spirits_near` | At least so many are in earshot. Pets count as spirits, because the game has them on the same side |

For a skill whose target is `self`, everything about the target (`target`, `target_health_below`, `foes_near_target` and so on) is about the
foe that is attacked. Only `foes_near_corpse` stays with the corpse nearest to the player.

Of several targets that fit, a skill takes the one with the highest priority, so `prefer_when` also chooses between them. Heals with
`target_health_below` take the one with the least health, and `foe` is always the one attacked. Attacks of the type `attack` can go
to `any_foe` and `most_grouped_foe` too, which is meant for bows and spears.

What cannot be seen:

- Which hex or enchantment a foe has, only that it has one. So hexes do not ask whether a foe is hexed, because the heroes put theirs
  on it too. They have `again_after`, with the time they last at rank 12. The same for conditions without a name above.
- The energy of others, and the health of minions and the pet.
- Whether a corpse was used already. A skill that did not work is tried again after 5 seconds, then 10, 20 and 40.
- Whether a foe is blocking. The engine takes it to be `blocking` for 8 seconds after an attack that can be blocked gave no combo
  point although the player was not blind. Attacks that can be blocked then count 25 less.

## Spirits

The engine remembers which spirits the player has made, from one fight to the next. A skill is not used again as long as all of its
spirits live, have at least 40% health, and have some foe within 1498, the range of a longbow, or within their `spirit_reach`. They choose
their targets themselves, so it does not have to be the foe of the player. A spirit only counts as the player's if it is of a kind that the
skill makes (`crates/gw-data/src/spirits.rs`), because those of heroes appear beside the player too. Spirits that are too
far away are brought with `Summon Spirits`, as soon as the player has a foe in range. While it recharges, they are not made again
either. That only happens if no skill with `out_of_reach` is on the bar, if it did not work, or if they are more than 5000 away, which is as
far as `Summon Spirits` reaches. On the way to the next foes, spirits that are 4000 behind are brought along for that reason, or 4700 with a
foe within 2500, so that `Summon Spirits` is ready when the fight begins. Skills that make spirits wait until a foe is in their reach.

## Ashes in the hands

Whoever uses an item spell holds the ashes of a spirit instead of a weapon, and cannot attack. The player then stays where it is and walks up
to no foe. The ashes stay in the hands until their time is over, unless the rule has `drop_when`:

| Ashes | What the player does | Why |
|---|---|---|
| Destructive Was Glaive | Holds them, and drops them for a foe next to it once the spell is ready again | 20% armor penetration for the skills of a ritualist while they are held, and damage around the player when they are dropped |
| Cruel Was Daoshen | The same, or at once for three foes | The same with 10%, and it recharges for 30 seconds |
| Grasping Was Kuurong | Drops them at once for two foes, or for one once the spell is ready again | Only dropping them does something: damage, and the foes fall down |
| Blind Was Mingson | Drops them for a foe next to it | Only dropping them does something: it blinds |
| Protective Was Kaolai | Drops them when somebody is below 70% health, also after a fight | Heals the whole party from any distance |
| Pure Was Li Ming | Takes and drops them when two of the party have conditions | Takes conditions from everybody in earshot |
| Anguished Was Lingwah | Holds them, and drops them when two hexes recharge and the spell is ready again | Hexes of a ritualist cost less and last longer, and dropping recharges them |
| Energetic Was Lee Sa | Holds them with less than 20 energy | Gives energy all the time, and the rest at the end by itself |
| Mighty Was Vorizun | Holds them | Dropping them takes the 30 energy away again |
| Attuned Was Songkai, Defiant Was Xinrae, Generous Was Tsungrai, Resilient Was Xiko, Tranquil Was Tanasen, Vengeful Was Khanhei, Vocal Was Sogolon | Holds them | They help while they are held |
| Lively Was Naomei | Not used | Revives only those who lie around the player |

Those that last long and help from the beginning are taken on the way to a fight already, see "Before a fight".

## Foes that are about to die

A skill for a foe that takes 1.5 seconds or longer is not used on one with less than 30% health, but on the nearest other one. The
party kills such a foe first in about half of the cases, and then the energy and the time are lost. A rule that names a health of
the target decides this itself. The same holds for hexes with an `again_after` of 8 seconds or longer, except on bosses.

How long a foe still lives is guessed from the health that it lost in the last 3 seconds. For the one that the player attacks, what foes
lost lately before they died counts too, as much as 1.5 seconds of watching, and a third of it for bosses. With that:

- `target_dies_within` puts a skill on a foe that will be dead by then. Assassin's Promise is used that way: it recharges everything
  if the foe dies in time, so it goes on early and the other skills are used up while it is on the foe.
- No skill with a casting time is used on a foe that will be dead 0.25 seconds after its end or sooner.

## Shouts, stances and other skills

Shouts, stances and attacks of pets that take no time are used while the player casts or attacks, up to three at once, as long as
the energy for the skill that is being used is left. The rules decide about them as about all others.

## Before a fight

When a foe is within 2500 and no fight has begun yet, the player uses the skills with `before_fight`, but only as long as 60% of all energy
is left for the fight. What is missing then is used in the fight as usual.

## What a skill costs

The game tells only the usual cost of a skill. The bot takes Expertise and Mysticism off by itself, 4% for each rank: Expertise for
attacks, rituals, touch skills and all skills of a Ranger, Mysticism for enchantments of a Dervish. What an effect takes off is said by
the skill that it comes from:

```json
"Glyph of Energy": {
	"type": "glyph", "priority": 81,
	"cheaper": {"of": "spell", "energy": [10, 25], "attribute": "Energy Storage"}
}
```

| Field | Meaning |
|---|---|
| `of` | The types of skills that cost less. `spell` stands for all types of spells, and `attack` for all attacks |
| `profession` | Only skills of this one |
| `energy` | So many points less at rank 0 and at rank 15 of the attribute |
| `percent` | So many percent less at rank 0 and at rank 15 |
| `attribute` | Left out if both numbers are the same |
| `at_least` | It costs so much in any case |

A glyph with `primes` is also used if the next spell can only be paid with it.

## Skills for the next skill

```json
"Glyph of Lesser Energy": {"type": "glyph", "priority": 83, "primes": {"next": "spell", "energy": 10}},
"Arcane Echo": {
	"type": "enchantment", "priority": 84, "before_fight": "only",
	"primes": {"next": "spell", "on_foe": true, "recharge": 12, "energy": 10, "not": "Assassin's Promise"}
}
```

`next` is the type of skill that uses it up. `spell` stands for all types of spells, and `attack` for all attacks. The rest says which of them are worth it:

| Field | Meaning |
|---|---|
| `skills`, `not` | Only these, or all but these |
| `on_foe` | `true`: only skills for a foe |
| `energy`, `recharge`, `activation` | They cost at least so much, or take at least so many seconds |

It is used only if one of them is ready, fits a target, and can be paid as well. As long as its effect is on the player:

- Skills that are worth it count 40 more.
- Others that would use it up wait if one that is worth it is ready within 1.5 seconds, unless their own priority is higher.

## Casters that go close

If at least two skills on the bar hit only foes next to the player, and there is no attack skill, the player walks up to the foe
whenever nothing else can be used. That counts spells, signets and skills that require `foes_near_self`, touch skills, and those with `close`.

## Weapon spells

An ally can only have one weapon spell. So one is not used on an ally that still has another one of the player, by its `again_after`.
Those that need an ally with little health are used all the same.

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

The types and requirements are from the lists of skills in the [Guild Wars Wiki](https://wiki.guildwars.com/wiki/List_of_skills).
Its page of the core skills of the necromancer could not be read: those rules are from memory, and so are those of the few skills
with the note "Not looked up". All priorities are a first guess. Rules
for the skills of the general builds on [PvXwiki](https://gwpvx.fandom.com/wiki/Category:Great_working_general_builds) were compared
with what their pages say about using them.

Switched off are skills for running, those that move the player out of the fight, and those that cost energy for as long as they are
on somebody else. Each says why in its `note`.
