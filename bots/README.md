The bots of Rust4GW. The format is described in `docs/bot-format.md`.

The files in `vanquishes` are made from the AutoIt files of [BotsHub](https://github.com/0clank/BotsHub), whose authors are named
there. Do not change them by hand: change `tools/src/vanquishes.rs`, then run

```bash
cargo run -p gw-tools -- vanquishes
```

With `--check` it only says whether they are up to date.
