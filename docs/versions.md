# Versions

The number is in `Cargo.toml`. It goes up when the bot walks or fights in another way, so that runs from before and after cannot be
compared. Changes to the simulated game, to the window or to the tools do not change it: those are on `main` as always.

| Version | Tag | What is different |
|---|---|---|
| 0.1.0 | `version/0.1.0` | Everything until 2026-12-26. All recordings without a version are from it |
| 0.2.0 | `version/0.2.0` | Shorter ways when a map is searched. In hard mode, Auto Vanquish goes first to where recordings show foes. The bot stays away from the exit of Bukdek Byway that takes the player early. |

It is shown in the title of the window, in the first line of each recording (`program`), and in what `mcp simulate` prints.

Whoever changes how the bot walks or fights gives it the next number: change `Cargo.toml`, add a line here, and push the tag
together with the commit.

## Simulating with the bot of an earlier version

To compare a change of the simulated game with recordings, the simulated bot has to be the one that played them. This puts the
repository as it is now, with all changes that are not committed, into the folder `../Rust4GW-0.1.0`, but with the bot of 0.1.0:

```bash
tools/earlier-bot.sh
cd ../Rust4GW-0.1.0
cargo run -p mcp --release -- simulate "Bukdek Byway"
```

Run it again after each change. Only what is different is built again. Change nothing in that folder, because it is overwritten. The
window cannot be built there, only `mcp`.

If it says that changes do not fit, somebody has changed the same lines of the bot after 0.2.0. Then `bot` in
the script has to leave that file out, or a new version is due.
