The bots of Rust4GW. The format is described in `docs/bot-format.md`.

The files in `titles`, `missions` and `utilities` were made from the AutoIt files of [BotsHub](https://github.com/0clank/BotsHub), whose authors are named
there. Now they are changed by hand.

The folders are not the categories of the window. Everything in `farms` and `runs`, and what is in `missions` itself, is in the category Farms there,
sorted by what it `gives`, as on the website.

In `missions`, the folders `prophecies`, `factions`, `nightfall`, `eye_of_the_north`, `challenge` and `elite` have every mission, also those
that no bot plays yet: they say `"planned": true`, see `docs/bot-format.md`.

`titles` also has the vanquishes with a fixed way. All of them are farms for a title: they take the blessing of each shrine, and those in Ferndale,
Drazach Thicket, Mount Qinkai and Silent Surf hand in the points for the Kurzick or the Luxon title. To vanquish any other map there is `auto/auto_vanquish`.

The ones in `auto` are written by hand: they search any map, and begin where the player stands. Only `zaishen.json` is different: it takes today's
Zaishen mission, bounty and vanquish, lets the other bots play them, and hands them in.

The one in `dev` is for filling `world/world.db`: it records the NPCs of all towns and outposts.

**The buyers in `utilities` spend your gold.**

The scripts in `farms`, `runs`, `titles` and in part of `missions` are written by hand, each as a `.json` file and a `.py` file of the same name.

`farms/nicholas_the_traveler` is for the weekly gifts of Nicholas the Traveler. It knows the 137 weeks (`nicholas_weeks.py`, the same as on the
website), takes what there is out of the storage chest, farms the rest and trades it. The best farm comes from `world/world.db`
(`nicholas_farms.py`): on recorded maps the groups that are worth the way, and on others the whole map. It says what it cannot get: what no foe
drops, and maps to which the character has no way.

Which bots of the original are still missing, and what they need, is in `docs/bots.md`.
