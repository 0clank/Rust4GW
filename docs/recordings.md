# Recordings and the skill file

Both are made on the user's PC, only by reading the game. The MCP server (`mcp.md`) gives an AI short
summaries of them, never the whole files.

To make a bot of what you play, see "Record a bot by playing" in `bot-format.md`.

## Record a run

- **Runs of a bot:** switch on "Record each run" in the settings of the window, below "Files".
- **Runs played by hand:** `cargo run -p mcp --release -- record`, and Ctrl+C at the end. With several clients, start it once for
  each, with the number that it shows.

The files are in `logs/recordings`, which git ignores: the names of heroes and the times can show who plays. The name of the
character is left out.

A file has one JSON object for each line. `t` is the time in milliseconds since the beginning, and `is` says what it is:

| `is` | Holds |
|---|---|
| `start` | Bot and file, and `clock`: milliseconds since 1970, to lay the recordings of several clients next to each other |
| `map` | Name, and whether it is an explorable area. Agents have new numbers after it |
| `party` | The player and the own heroes with professions, attributes and skills. Again whenever something of it changes |
| `seen`, `gone` | Somebody comes into sight or leaves it: side, model, level, profession |
| `places` | Those who changed: `a` agent, `x`, `y`, `hp` and `en` in percent, `fx` effect bits, `kd` knocked down |
| `casts` | Somebody begins to use a skill |
| `recharges` | A skill of the party has been used and recharges |
| `effect` | An effect on somebody of the party begins or ends |
| `target`, `died`, `revived` | |
| `step`, `message`, `dialog`, `chest`, `user` | What the bot reports |
| `end` | Why the run has failed, or `null` |

The party is written up to 5 times in a second, all others once. In outposts only the own party is recorded.

Not in it: damage numbers, what blocks or misses, casts shorter than 0.2 s, skills without casting time of foes, adrenaline
skills without recharge, dialogs and items picked up while the user plays by hand.

How often a skill was used cannot be told from one kind of line. A skill without recharge has no `recharges`, and one without
casting time mostly has no `casts`. In a real run Death Blossom had 20 `casts` and 1 `recharges`, and nobody knows why yet. So
the overview shows both numbers. A foe with `died` at the same `t` as its `seen` was dead before, and is no kill.

The energy of heroes of other players cannot be read. For several accounts, record each client.

## Save the skills

`cargo run -p mcp --release -- skills` writes `data/skills.json` with all skills: costs, times, attribute, and the values at
the ranks 0 and 15. Fields that end in `_id` or `_bits` are numbers as the game has them. Descriptions are not in it.
