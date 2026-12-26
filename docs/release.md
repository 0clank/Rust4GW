# Releases

A tag makes a release:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The workflow `.github/workflows/release.yml` then builds `Rust4GW-v0.1.0.zip` on Windows, tries it, and puts it on the
[releases page](https://github.com/0clank/Rust4GW/releases). Any name without `/` will do for a tag. Those that begin with `version/` make no release, see [versions.md](versions.md). If something fails, there is no
release.

To build a zip without a release, start the workflow "Release" by hand on GitHub, or on Windows:

```powershell
./tools/package.ps1
./tools/try-package.ps1 -Zip target/package/Rust4GW-test.zip
```

## What is in the zip

One folder, `Rust4GW`, with

- every program in `apps/`. A new one, such as the MCP server or the launcher, is found by its folder and needs no change here
- `gw-python.exe` and the embeddable package of Python, which have to lie next to `rust4gw.exe`: see `python.md`
- `bots`, `skills` and `LICENSE`. Changes the user made in there are lost when a new version is unpacked over it

The settings of the user are in `conf` in the same folder. The zip has none, so a new version can be unpacked over the old one.

`try-package.ps1` unpacks the zip and has `gw-python` play a short script on the simulated game. It does not open the window and
never looks for the real game.

## Another version of Python

Change the version and the checksum at the top of `tools/package.ps1`. The checksum is on the page of the version on python.org.
The programs run with any Python from 3.13 on, but `try-package.ps1` looks for `python313.dll`.
