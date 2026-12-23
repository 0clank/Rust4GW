The bots of Rust4GW. The format is described in `docs/bot-format.md`.

The files in `vanquishes`, `titles` and `missions` are made from the AutoIt files of [BotsHub](https://github.com/0clank/BotsHub), whose authors are named
there. Do not change them by hand: change `tools/src/vanquishes.rs`, then run

```bash
cargo run -p gw-tools -- vanquishes
cargo run -p gw-tools -- routes
```

The second one makes those in `titles` and `missions`. With `--check` they only say whether the files are up to date.

Which bots of the original are still missing, and what they need, is in `docs/bots.md`.
