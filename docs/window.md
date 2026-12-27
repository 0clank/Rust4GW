# Looking at the window without Windows

`tools/window.sh` opens the window on a Linux computer that has no screen, and takes pictures of it. So a change to the window can be
checked in a cloud container, without the user's PC. It uses the simulated game with its two demo characters. On Linux the program
cannot reach the real game at all.

## Once per container

```bash
sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev mesa-vulkan-drivers xvfb xdotool imagemagick
```

The first two are for building, `mesa-vulkan-drivers` draws without a graphics card. Python 3.13 with its shared library is needed for
Python bots, see `python.md`. Without it, everything else works.

## Use

```bash
tools/window.sh start                   # builds and opens the window
tools/window.sh shot /tmp/window.png
tools/window.sh click 260 393           # the search field
tools/window.sh type mantids
tools/window.sh scroll 1400 1000 10     # 10 lines down
tools/window.sh key F5                  # starts the selected bot
tools/window.sh size 420 800            # as narrow as a phone
tools/window.sh stop
RECORDINGS=/some/folder tools/window.sh start   # shows the recordings of this folder too
```

- The first build takes about 3 minutes on 4 cores. Give the command that much time, or run `cargo build -p bot` before.
- X and Y are pixels of the picture, which is twice the size of the window: 2480 by 1600 at the start. A viewer may show it smaller.
- The window looks different from 1,100 wide on, below that, and below 700. Check a change to its layout at 1240, 860 and 420.
- Take a picture after each click. Buttons and tabs move, for example when a bot starts.
- Each start uses the default settings, a new copy of `bots` and `skills`, and `world` as it is, for the maps. After a change, start it again.
- The window's settings, logs and error messages are in `/tmp/rust4gw-window`, nothing is written to the repository.

## Skill pictures

The window loads pictures and descriptions of skills from the wiki, which a cloud container may not reach. Then it shows the initials
of the skill and an error message. The script takes both from `/mnt/project-files/skill-pictures`, or from the folder in
`SKILL_PICTURES`. These are copies of the folders `skill_icons` and `skill_descriptions` in `data` on the user's PC, with the 137 skills that
were shown there until 26 December 2026. They belong to the wiki and the game, so they do not go into the repository.

## What it cannot show

- Anything about the real game: that is still checked by the user, at the gates.
