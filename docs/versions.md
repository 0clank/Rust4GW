# Versions

The number is in `Cargo.toml`. It goes up when the bot walks or fights in another way, so that runs from before and after cannot be
compared. Changes to the simulated game, to the window or to the tools do not change it: those are on `main` as always.

| Version | Commit | What is different |
|---|---|---|
| 0.1.0 | `95ba16b6` | Everything until 2026-12-26. All recordings without a version are from it |
| 0.2.0 | `ffd4b3b0` | Shorter ways when a map is searched. In hard mode, Auto Vanquish goes first to where recordings show foes. The bot stays away from the exit of Bukdek Byway that takes the player early |
| 0.3.0 | `1a264da9` | The player uses the skills of its builds as they are meant: Assassin's Promise early enough, shouts during other skills, glyphs for spells that are worth them, enchantments before the fight, and casters whose spells hit around them go close. Decisions 838 to 843. The heroes are as before |
| 0.4.0 | `86a18d3` | The bot attacks the foe that is worth most and not the nearest, and turns to a much better one, see [targeting.md](targeting.md). The next skill is sent before the aftercast of the last one is over, and a weapon set with more energy is not taken for attack skills. Decisions 1255, 1256, and 1294 to 1296. Since `83854fa` a foe behind a wall counts as far away as the way around it, decision 1318. The user had built nothing in between, so this has no number of its own |
| 0.5.0 | `89868d3` | The bot goes to all foes that it knows before it searches the rest of a map, goes up to those that its way only passed, lures those beside an exit, and ends after the last one without going back to where it got stuck. Right after it, `gw-engine: Auto Vanquish counts ground as seen from 4,500` belongs to it too. Decisions 1270 to 1275. In 240 simulated runs of each, ways are 3% shorter with Auto Vanquish, 11% on maps without recorded foes and 2% with Auto Vanquish and Explore |
| 0.6.0 | `1f2f47e` | Spirits are only called or made again when no foe is in their reach, and the bot no longer takes spirits of heroes for its own. Each item spell of a ritualist is played as it is meant, see "Ashes in the hands" in [skill-rules.md](skill-rules.md): most are held, those with damage are dropped for foes beside the player, Protective Was Kaolai for the hurt, and whoever holds one walks up to no foe. Since `459d06e` the bot works out what skills really cost, and does not take each ritual with Soul Twisting for failed. Decisions 1265 to 1268, and 1370 to 1378 |

It is shown in the title of the window, in the first line of each recording (`program`), and in what `mcp simulate` prints.

Whoever changes how the bot walks or fights gives it the next number: change `Cargo.toml` in that commit, and add a line here in
the next one, because a commit cannot name itself.

## Simulating with the bot of an earlier version

To compare a change of the simulated game with recordings, the simulated bot has to be the one that played them. This puts the
repository as it is now, with all changes that are not committed, into the folder `../Rust4GW-0.1.0`, but with the bot of 0.1.0.
The bot of 0.2.0 is made in the same way, with its number instead:

```bash
tools/earlier-bot.sh 0.1.0
cd ../Rust4GW-0.1.0
cargo run -p mcp --release -- simulate "Bukdek Byway"
```

Run it again after each change. Only what is different is built again. Change nothing in that folder, because it is overwritten. The
window cannot be built there, only `mcp`.

The folder `skills` belongs to the bot too. Commits after 0.3.0 that change the bot stay in, unless they are taken out as well: put
the number of the next version into the script like `newest`.

Of `crates/gw-simulate/src/lib.rs`, 0.1.0 only goes without the lines that tell the bot where foes are.

On 2027-01-01 the script does not fit any more for 0.1.0, because `pathing/grid.rs` has changed since then. It still works at `d19085fc`. So
0.1.0 was made from `crates/gw-engine`, `crates/gw-json` and `skills` of there, and the simulated game of today. `crates/gw-simulate` needs four
small changes for it, because that bot knows no farms in steps and no places of foes.

The recordings of 24 December up to 21:18 are from a bot that is older still, and uses many skills in another way. `bebabc8a` comes near to it.

If it says that changes do not fit, somebody has changed the same lines of the bot later. If that commit only made the bot of 0.2.0
faster, add it to `faster` in the script. If it only added something that no earlier bot does, such as missions, add it to `later`.
Otherwise `bot` in the script has to leave that file out.
