# Whom the bot attacks

The player chooses a target and shows it to the heroes, and nearly everything that the party does in a fight follows from it. The bot takes
the foe that is worth most (`crates/gw-engine/src/worth.rs`), counted in points of health for each second that the party attacks it:

| | Points | From |
|---|---|---|
| Each foe within 252 of it, up to five | + 27 | In 6,429 recorded targets, each one took 24.8 ± 1.0 more damage in a second from all others, and 30.2 ± 1.6 with the newest team |
| No armor of a warrior, ranger or paragon | + 15 | Warriors and rangers took 15 to 20 less |
| Each 500 that it is further away than 700 | − 48 | The party did so much less, because some had to walk |
| It does not fight yet, but others do | − 60 | It may bring others |
| What it heals and hurts in a second, times the seconds that the fight still lasts, by the seconds until it is dead | + | The sooner it is dead, the longer it does nothing. `crates/gw-data/src/foes_in_fights.txt` has what each kind did in the recordings |
| For a player with attack skills for axe, daggers, hammer, scythe or sword: the way to it | − 150 for each second of walking, by the seconds until it is dead | On the way the player does no damage |

Of several that are worth the same, the nearest one is attacked. Some things come before all that:

- A target that the user has chosen is kept.
- Foes named in `first` of a goal, see [bot-format.md](bot-format.md), are attacked before all others.
- A foe that would lead the player away from those that the fight is about is left out.

How far away a foe is counts as the way on foot, if the bot knows the ground. One behind a wall can be 1,000 away and need a way of 9,000, and the
game leads the player all that way, maybe through another group. So a foe to which the way is 1,500 longer than the straight line is left alone as
long as it does not fight. The bot comes to it later, on a way that it plans itself. Foes of a goal of a mission are fought all the same.

Before a fight the player only goes so close that its target does not notice it. That ends as soon as any foe near it fights.

The target is kept until it is dead, except for one that is worth 40 more, such as a healer that has just come into reach. That only happens with
rules for the skills of the player.

## Work out anew what foes do

After new recordings, with all of them in one folder, packed or not:

```bash
python3 -I tools/foes-in-fights.py logs/recordings > crates/gw-data/src/foes_in_fights.txt
```

It counts what each kind of foe healed others and took from the party, its spirits and minions, for each second that it fought. Kinds that were seen
only shortly are pulled towards what is usual for their profession, and kinds that are not in the file count as usual.

## Compare two ways to choose

Build `mcp` with each, and let both play the same maps with the same seeds and the same team:

```bash
mcp simulate "Panjiang Peninsula" --runs 4 --seed 400 --team RECORDING
```

One map alone says nothing, because chance changes the time in fights by more than targets do. It took about 27 maps with four runs each. In the
simulation, foes around the target only add 11 ± 2 damage in a second and not 25 to 30, so a real party probably gains more from a crowd than the
simulation shows.
