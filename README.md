# Rust4GW

A port of [0clank/BotsHub](https://github.com/0clank/BotsHub), a bot hub for Guild Wars 1 written in AutoIt, to Rust.

- **Rust** for the core that talks to the game, and for the window ([GPUI](https://gpui.rs/))
- **Every bot is a JSON file**, with a Python script when it has to make its own decisions
- **Python is optional**: the program and all JSON bots work without it

Nothing can be used yet. See [docs/STATUS.md](docs/STATUS.md) for what is built.

## Documents

| File | Holds |
|---|---|
| [docs/plan.md](docs/plan.md) | Goal, architecture, decisions, phases |
| [docs/decisions.md](docs/decisions.md) | Every decision made for the port, and why |
| [docs/bot-format.md](docs/bot-format.md) | The JSON format of all bots |
| [docs/skill-rules.md](docs/skill-rules.md) | The JSON rules for using skills in a fight |
| [docs/bot-example.json](docs/bot-example.json) | One JSON with every field and action |
| [docs/mcp.md](docs/mcp.md) | The MCP server, with which an AI looks at runs, bots and builds |
| [docs/recordings.md](docs/recordings.md) | Recording runs, and saving the skills of the game |
| [docs/hosting.md](docs/hosting.md) | The build editor and the map viewer on a server with Coolify |
| [docs/versions.md](docs/versions.md) | What the version numbers mean, and how to simulate with an earlier bot |
| [docs/release.md](docs/release.md) | How a version is released, and what is in the zip |
| [docs/orchestrator.md](docs/orchestrator.md) | Work packages, test gates, how the port is run |

## Download

The zip of each version is on the [releases page](https://github.com/0clank/Rust4GW/releases), for Windows with 64 bit. Unpack it
anywhere and start `rust4gw.exe`. Python is in it, nothing has to be installed.

## Get the code

```powershell
git clone https://github.com/0clank/Rust4GW.git
```

Building needs Rust 1.100 or newer: `rustup update stable`.

## Porting with Claude Code

Open the repository in Claude Code and type `/port`. It picks the next work packages and hands them to the agents in
`.claude/agents`. After a test in the game, report the result with `/gate`.

## Licence

Apache 2.0, like BotsHub, which this is derived from. Its authors are listed in
[CREDITS.md](https://github.com/0clank/BotsHub/blob/master/CREDITS.md).
