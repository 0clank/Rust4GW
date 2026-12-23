The bots of Rust4GW. The format is described in `docs/bot-format.md`.

The files in `vanquishes`, `titles`, `missions` and `utilities` are made from the AutoIt files of [BotsHub](https://github.com/0clank/BotsHub), whose authors are named
there. Do not change them by hand: change `tools/src/vanquishes.rs` or `tools/src/dungeons.rs`, then run

```bash
cargo run -p gw-tools -- vanquishes
cargo run -p gw-tools -- routes
cargo run -p gw-tools -- dungeons
cargo run -p gw-tools -- buyers
```

The two in `auto` are written by hand: they search any map, and begin where the player stands.

`routes` and `dungeons` make those in `titles` and `missions`, and `buyers` those in `utilities`. **The buyers spend your gold.**
With `--check` they only say whether the files are up to date.

The scripts in `farms`, `runs` and in part of `missions` are written by hand, each as a `.json` file and a `.py` file of the same name.

Which bots of the original are still missing, and what they need, is in `docs/bots.md`.
