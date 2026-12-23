# Decisions

Every decision made for the port, newest last. A new decision gets the next number. One that is replaced stays, with a note
what replaced it. **By** says who decided: the user, the plan (`plan.md`, written with the user), or Claude while building.
Decisions by Claude can be changed by the user at any time.

## From the plan, 2026-12-22

| No. | Decision | Reason | By |
|---|---|---|---|
| 1 | The core and the window are written in Rust | The compiler checks where mistakes crash the game | Plan |
| 2 | Every bot is a JSON file with either `actions` or a Python `script`, never Rust | Changed and shared without recompiling | Plan |
| 3 | JSON first. Python only for bots that make their own decisions | Simpler to check and to show in the window | Plan |
| 4 | JSON has no variables, loops or conditions | It would slowly become a programming language | Plan |
| 5 | Python is an add-on: a separate program made with PyO3, with its own runtime | The app and all JSON bots must work without it | Plan |
| 6 | The window uses egui | The alternative at that time, wgui, was only beginning | Plan. **Replaced by 24** |
| 7 | The game is reached from outside its process, no DLL | As today. A crash in a bot usually leaves the game running | Plan |
| 8 | Injected code is built with `iced-x86` | Replaces the homemade assembler | Plan |
| 9 | One bot worker per game client | A stuck bot must not stop the others | Plan |
| 10 | The existing campaign files and `conf/teams.json` stay readable | The 29 EotN steps and personal teams carry over | Plan |
| 11 | The AutoIt code is not changed. It is a submodule fixed to one version | It keeps working until each replacement is proven | Plan |
| 12 | The first bot is the vanquish of Mount Qinkai | The shortest fixed vanquish, and needs no pathing | Plan |
| 13 | AutoIt and Rust never modify the same client. A client with the marker `GWA2RAPI` is refused | Both redirect the same places in the game | Plan |
| 14 | No code from Py4GW or GWCA | Their licences have not been checked | Plan |

## While building

| No. | Date | Decision | Reason | By |
|---|---|---|---|---|
| 15 | 2026-12-22 | The port is collected on the branch `claude/project-thread-74b1p5`, not on `main`. Agents start from there | The session may only write to this branch | Claude. **Replaced by 29** |
| 16 | 2026-12-22 | Bots never use `Game` directly but a `Session` around it | Stop, take over, waiting and messages are handled in one place | Claude |
| 17 | 2026-12-22 | All commands are one enum, `Command`, sent through `Session::send`. It has only what phase 2 needs | One way to the game. It grows with the bots | Claude |
| 18 | 2026-12-22 | A command after a take over on another map ends in `Error::Interrupted`. The original leaves out the command and goes on | The bot would walk to points of the wrong map | Claude |
| 19 | 2026-12-22 | A value that cannot be read is an error, never 0 | In the original, an unreadable count of foes looks like a finished vanquish | Claude |
| 20 | 2026-12-22 | `gw-memory` has a shared trait `Memory`, with made-up memory for tests | B1, B2 and `gw-api` need the same one | Claude |
| 21 | 2026-12-22 | `tools` is part of the workspace | The checks cover it | Claude |
| 22 | 2026-12-22 | Lints forbid `unsafe` outside `gw-memory`, and `unwrap`, `expect` and `panic` outside tests | The compiler enforces the rules of `CLAUDE.md` | Claude |
| 23 | 2026-12-22 | The main session may start Guild Wars on the user's PC and inject the port into it if needed. Agents still never touch the game | The user allowed it | User |
| 24 | 2026-12-22 | The window uses [GPUI](https://gpui.rs/) instead of egui, version 0.3 with `gpui_platform` | Asked for by the user | User |
| 25 | 2026-12-22 | No extra widget library for GPUI for now | The first window needs only lists, buttons and a log | Claude |
| 26 | 2026-12-22 | The workspace needs Rust 1.100 or newer | GPUI follows the latest stable Rust and did not build with 1.97 | Claude |
| 27 | 2026-12-22 | Every decision is written down in this file | Asked for by the user | User |
| 28 | 2026-12-22 | The interfaces of `gw-core` stand, and B1, B3 and B5 are the first packages | They need no game and lead to the first game test and to the fighting code | User |
| 29 | 2026-12-22 | The port goes straight to `main`, and every commit is pushed. Agents still work on their own branch, which the main session merges after the checks | Asked for by the user | User |
| 30 | 2026-12-22 | The whole code section is searched for patterns. The original stops after 6 MB | A pattern further back is found instead of giving a wrong address | Claude |
| 31 | 2026-12-22 | A pattern that is not found blocks only what needs it. Reading works without the ones for commands | After a game update it stays clear what is broken, and the rest works | Claude |
| 32 | 2026-12-22 | Maps are looked up by name and time: eight towns have another map ID during festivals | The original decides once at start and is wrong when a festival begins meanwhile | Claude |
| 33 | 2026-12-22 | Items with the placeholder ID 999999 count as unknown | They are not real IDs | Claude |
| 34 | 2026-12-22 | `$ID_LIONS_ARCH_CANTHAN_NEW_YEAR` in `GWA2_ID_Maps.au3` is corrected to `..._CANTHANS_NEW_YEAR` | The name is not declared, and `TitleTour.au3` shows which map is meant | Claude |
| 35 | 2026-12-22 | On the user's PC the port is built in the normal `target` folder of the repository, which git ignores | Asked for by the user: the program is easy to find there | User |
| 36 | 2026-12-22 | A game client is opened with the right to read only until commands are built. The original asks for full access | A mistake while reading cannot change the game | Claude |
| 37 | 2026-12-22 | While a map loads, player, target, party, skill bars and vanquish are `NotLoaded` | The original shows values of the last map | Claude |
| 38 | 2026-12-22 | A file with parts that are not built yet is valid, and `File::not_built_yet` lists them before the run. Until phase 3 a bot has to say `"team": "keep"`, `"loot": false` and `"chests": false` | Nothing is left out silently | Claude |
| 39 | 2026-12-22 | A variant of a bot changes single fields and replaces whole lists | `bot-format.md` does not say. The simplest reading | Claude |
| 40 | 2026-12-22 | Nothing with the user's in-game name is committed or pushed: no pictures, logs or program output from the game. Hero and account names count too | Asked for by the user | User |
| 41 | 2026-12-23 | Packages behind a gate are written before the gate is passed. What was not tried in the game is listed in `STATUS.md`, and no gate counts as passed | The user is away from the PC and asked to skip only what needs it and go on. Replaces "work that depends on it may not" in `orchestrator.md` for now | User |
| 42 | 2026-12-23 | `gw-engine` says how a walk or fight ended (`Ended`): done, time limit, map changed, party wiped. The original counts all as success | A time limit is visible without changing what the bot does | Claude |
| 43 | 2026-12-23 | Hard mode is set with the packet, not the `SetDifficulty` function | The original does the same, and the pattern is not found in the current game | Claude |
| 44 | 2026-12-23 | The window refuses to start bots on the real game until the commands were tried there | A bot must not be the first test of injected code | Claude |
| 45 | 2026-12-23 | The five bytes at MainStart are changed while all threads of the game are paused, and only if none stands inside them. The right to write is asked for by the first command, not when a client is opened | The original changes them while the game runs, which can crash it. A client that is only read is never changed | Claude |
| 46 | 2026-12-23 | Travel, exits, talks and resigning have time limits and more tries than the original, and NPCs must be near the given point | The original waits for ever if there is no NPC or a portal does not open | Claude |
| 47 | 2026-12-23 | Being in a mission with the map ID of its outpost does not count as being in the outpost | The original does nothing then and stays in the mission | Claude |
| 48 | 2026-12-23 | An area counts as vanquished only in hard mode, with at least one kill and no foes left | Counts are 0 in normal mode and could be 0 right after entering | Claude |
| 49 | 2026-12-23 | The vanquish files are made by `gw-tools vanquishes` from the AutoIt files | No point is typed by hand | Claude |
| 50 | 2026-12-23 | From phase 3 on an agent builds a whole slice: the types and commands in `gw-core`, reading and sending, the simulated game and the functions on top. Changes to `gw-core` only add | The interfaces of these parts follow from the same source the agent has to read anyway | Claude |
| 51 | 2026-12-23 | After a wipe a JSON bot waits up to 120 s for a shrine and does the same action again. The sixth wipe ends the run | `AutoSweep.au3` does this. The vanquishes of the original run on through the remaining points and call it a success | Claude |
| 52 | 2026-12-23 | A run ends with travelling back to the outpost, after success and failure, but not after stop. Repeat is off by default and goes on after a failed run | As the original, except for the default: an unasked second run is the worse surprise | Claude |
| 53 | 2026-12-23 | Moves are sent without a plane | `AutoSweep.au3` notes that planes made the player walk into walls | Claude |
| 54 | 2026-12-23 | Attributes are read, only the missing steps are sent, and the result is checked. Points that are missing are an error after the skills were loaded | The original sends 12 down and 12 up blindly and says nothing | Claude |
| 55 | 2026-12-23 | A party that is already right is left alone, and only missing heroes are added | Saves time and commands | Claude |
| 56 | 2026-12-23 | The layout of the injected code is version 2. A client changed by version 1 has to be restarted | New functions were added | Claude |
| 57 | 2026-12-23 | Picking up and chests are a `Looter` that the caller owns for the whole run, not fields of `FightOptions` | It has to remember opened chests over several walks, and the loot rules are the user's, not the bot's | Claude |
| 58 | 2026-12-23 | Foes that come while looting are fought first, then the looting goes on. The original loots on and is hit | A dead player loots nothing | Claude |
| 59 | 2026-12-23 | With full bags only gold and items that stack onto a carried one are picked up, in every bot. In the original only `AutoSweep.au3` does so | The others wait up to 12 s in front of each item | Claude |
| 60 | 2026-12-23 | After opening a chest it is checked whether an item fell out or a lockpick is gone. If not, it is tried up to three times and then left. Someone who cannot reach a chest leaves it after three walks | The original counts the chest as opened in any case | Claude |
| 61 | 2026-12-23 | Consumables count as used when their effect shows up or the stack gets smaller. `Consumables::missing` names the required ones that are missing, so that a run can be refused before it starts. Running out later is only a warning | The original does not look, so a lost command stays unnoticed | Claude |
| 62 | 2026-12-23 | The defaults of the loot settings are a copy of `Pick up items` in `Default Loot Configuration.json`, and a test compares both | The program works without the original beside it | Claude |
| 63 | 2026-12-23 | The Python interpreter is a cargo feature that is off by default, with the stable interface from Python 3.13 on | Everything else builds and is tested without Python, also on Windows | Claude |
| 64 | 2026-12-23 | Stop raises an exception in a script that `except Exception` does not catch. After 5 s the window ends the program | A script cannot keep a client by mistake | Claude |
| 65 | 2026-12-23 | The Minotaurs run fails when the party is wiped. The original calls it a success | Wrong results hide problems. As decision 51 | Claude |
| 66 | 2026-12-23 | Without a team of the user, a bot with the team `"user"` plays with the party as it is, after a warning | As the automatic team setup of the original. Otherwise nobody could play before making a team | Claude |
| 67 | 2026-12-23 | What the bot file asks for is an error if it is missing: profession, player build, party size, and with `required` every hero with its build. What comes from the user's own team is only a warning. The build of the bot goes before that of the user's team | The file says what the bot needs to work. The original only warns | Claude |
| 68 | 2026-12-23 | Actions name heroes by their place in the list of the bot, counted without those that `with` leaves out. If one is missing, the others keep their numbers. `flag` and `behaviour` leave it out, `hero_skill` fails | Otherwise an order would go to the wrong hero | Claude |
| 69 | 2026-12-23 | A bot that begins in the middle of a run, in the field, goes back to the outpost if its build, the size of its party or its required heroes are not right | They can only be changed there | Claude |
| 70 | 2026-12-23 | The layout of the injected code is version 3, for the skills of heroes | A new function was added | Claude |
| 71 | 2026-12-23 | A run that cannot begin ends with `Error::Refused`: wrong profession, required items missing, too few free slots. This is checked before anything happens in the game, the player does not travel, and the run is not repeated | The user has to do something first. The original pauses the loop then | Claude |
| 72 | 2026-12-23 | `gw_json::Setup` does everything before the first action, for JSON bots and scripts. Failing to hand in faction points or to get gold is only a warning | Both kinds of bots behave the same. The run is worth it without these | Claude |
| 73 | 2026-12-23 | The walker holds the `Looter` while it walks, one for the whole run, also across maps. Campaign steps loot but leave chests closed | As `CampaignStory.au3`. Opened chests are remembered | Claude |
| 74 | 2026-12-23 | `gold: 150` in the vanquishes, with only what is missing taken from the storage chest | The original withdraws 100, although the blessing and the bribe cost 150 together | Claude |
| 75 | 2026-12-23 | Faction points are handed in as a donation. Trading them for materials is not offered yet | Donation is the default of the original | Claude |
| 76 | 2026-12-23 | An allowed conset is only used in hard mode | Most bots of the original ask for hard mode first, and consets are expensive | Claude |
| 77 | 2026-12-23 | The vanquishes and the Minotaurs keep the party as it is | The bots of the original do nothing about it. Only its automatic team setup does, which is off by default | Claude |
| 78 | 2026-12-23 | Files of the user that cannot be read are replaced by the defaults, after a warning. Loot settings are read from `conf/loot/Default Loot Configuration.json` | As the original. Its choice of another file is not offered yet | Claude |
| 79 | 2026-12-23 | While waiting for the user to equip Ursan Aura there is a warning in the log, but no sound | The window has no sounds yet. The original beeps every 30 s | Claude |
| 80 | 2026-12-23 | The window shows a campaign as one bot with its steps. It is not repeated after a success, and after a failed step only with "Repeat". Clearing the checkmarks has to be pressed twice | As the original, which asks in a window of its own | Claude |
| 81 | 2026-12-23 | Which side a character is on (Luxon or Kurzick) and a step to stop after cannot be chosen in the window yet | No step needs the side so far: the campaign that exists has only steps for all characters | Claude |
| 82 | 2026-12-23 | An item is kept whenever anything about it is in doubt: unreadable values, unknown upgrades, contradicting settings, an ID that does not fit the type. The slot is read again right before each sale and salvage | Selling and salvaging cannot be undone | Claude |
| 83 | 2026-12-23 | An item wanted for both salvage and sale is not sold, even if the salvage failed. Kits are taken only from the bags, only simple salvage kits are used | Same reason | Claude |
| 84 | 2026-12-23 | The 7-digit upgrade patterns: `STRUCT_MOD_HEAVY` gets the missing digit from its siblings, the 19 `STRUCT_INHERENT_OF_*` are searched without their last digit | The right digit does not follow from the source. This finds more than the original, so it only keeps more | Claude |
| 85 | 2026-12-23 | The hooks for traders and for dialogs are only put into the game when a command needs them. The injected code is version 4 | Change as little of the game as possible | Claude |
| 86 | 2026-12-23 | Identify, salvage, sell and store are off until the user switches them on. Before every clearing the plan is in the log, then there are 10 s to press stop, unless items are only stored | Sold and salvaged items are gone for good | Claude |
| 87 | 2026-12-23 | A chosen loot file that is missing or broken sells, salvages and stores nothing. The dry run is allowed on the real game | A typing error must not sell anything, and the dry run only reads | Claude |
| 88 | 2026-12-23 | "Sell" also covers buying what the settings want. With salvage off, an item ticked for salvage and sale stays. With storing off nothing is parked in the storage. Only gold still goes there to empty a full purse | Off means off | Claude |
| 89 | 2026-12-23 | A campaign with full bags plays on after a warning, a bot is refused | As the original does for campaigns, decision 71 for bots | Claude |
| 90 | 2026-12-23 | The run log is off by default, goes to `logs/`, which is not in git, and replaces the name of the character | Decision 40 | Claude |
| 91 | 2026-12-23 | Heroes in scripts are numbered by their place in the bot file. Orders to a hero that did not join do nothing | The numbers do not move when a hero is missing | Claude |
| 92 | 2026-12-23 | Scripts that use `leave_outpost` end a run by resigning instead of travelling | The party then stands at the exit for the next run, as in the original | Claude |
| 93 | 2026-12-23 | Waits without an end in the farms got limits: 20 s for forced skills and aggro, 30 s for energy and adrenaline, 60 s for Shadow Form | Every wait has a limit | Claude |
| 94 | 2026-12-23 | `buy` names what the character carries afterwards and the most gold to spend. Each purchase is checked, and a purchase that is refused ends repeating | A second run must not buy twice, and gold is gone for good | Claude |
| 95 | 2026-12-23 | Buy All splits its 120,000 gold as iron 48,000, bones 24,000, dust 48,000 | The original has no split. This is the ratio of its single buyers | Claude |
| 96 | 2026-12-23 | Voltaic is only there for the user's own team, and Tunnels Custom is ported although its source calls it a prototype | The fixed team switches hero skills in the middle of a run, which the format cannot say | Claude |
| 97 | 2026-12-23 | One run of Vaettirs is the way there and up to 10 rounds, and dying ends it | The original never leaves the area. Our scripts begin anew at the outpost | Claude |
| 98 | 2026-12-23 | Farms that wait for foes or a quest that is missing fail with a message that names the quest | The original goes on without foes | Claude |
| 99 | 2026-12-23 | `/stuck` is a command of its own, and there is none for free text in the chat. The engine sends it at most every 10 s, and never for a dead player | The original warns that too many can get an account banned, and a bot must not write what others can read | Claude |
| 100 | 2026-12-23 | Title points that cannot be read are an error, not 0. The blessing of a title is then taken | 0 would look like a real value | Claude |
| 101 | 2026-12-23 | Cathedral of Flames goes in and out once if the player begins far from Gron | The original does this in its first run only, but our scripts remember nothing between runs | Claude |
| 102 | 2026-12-23 | Dying at the last group of Feathers is a failure | The original calls it a success, although the player is dead | Claude |
| 103 | 2026-12-23 | The window may start bots on the real game. This ends decision 44. The test of skills and map changes by itself is skipped | Walking and targets worked in an outpost, and the user wants to go straight to a bot | User |
| 104 | 2026-12-23 | The first bot in the game is `farms/first_try.json`: from Kaineng Center through the first part of Bukdek Byway in normal mode, in JSON. The points are those of `BukdekByway.au3` | The user wants a common city as the start. It is short, needs no Python, spends no gold and sells nothing | User, Claude |
| 105 | 2026-12-23 | A run ends as failed, and is not repeated, when the user goes to another character. The window notices it when it looks at the clients, every 2 s | Seen in the game: the bot went on. The other character has other items and outposts | Claude |
| 106 | 2026-12-23 | The second test bot is a short fight in normal mode, `farms/first_fight_*.json`, from Rata Sum or from House zu Heltzer. They replace `first_try.json` | The first one met no foes. These routes come from vanquishes, with foes near the city | Claude |
| 107 | 2026-12-23 | `run` still goes in straight lines, but looks for a way around with the walkable ground when the player gets stuck | Seen in House zu Heltzer. The original goes on after getting stuck and tries the way again until it is outside | Claude |
| 108 | 2026-12-23 | Bots that begin where the player stands say `"start": "here"`. They may not ask for anything that needs an outpost, never travel, and are refused with fewer than 5 free slots | A `start` that was forgotten is still found as a mistake | Claude |
| 109 | 2026-12-23 | In normal mode the area search is done when all that can be reached was seen. The vanquish counter is only looked at in hard mode | Seen in the game: it stays at 0 killed and 0 left in normal mode | Claude |
| 110 | 2026-12-23 | Auto Vanquish is refused in an area that is already vanquished | This ends Repeat too. The original pauses there | Claude |
| 111 | 2026-12-23 | The way out of an outpost goes around walls in Python bots too | The same as decision 107 | Claude |
| 112 | 2026-12-23 | One run of Spirit Slaves is the way there and up to 4 rounds. Keiran begins each run in Eye of the North | The same as decision 97: a run begins and ends in an outpost | Claude |
| 113 | 2026-12-23 | Python is started before the thread that listens to the window | On Windows every Python bot hung at the start otherwise | Claude |
| 114 | 2026-12-23 | Tasca eats a Birthday Cupcake only if the user allows consumables | The original forces it. The user's setting decides in all other bots | Claude |
| 115 | 2026-12-23 | Dying always ends a run of Boreal and Tasca as failed | The same as in Pongmei. The original counts Tasca as a success if a chest was opened before | Claude |
| 116 | 2026-12-23 | Tasca has time limits: 120 seconds per point, 30 for energy, 60 for Shadow Form, 15 minutes in all. Boreal has 10 minutes in all | The original has none, and every wait needs one | Claude |
| 117 | 2026-12-23 | A script may begin with `"start": "here"`. Nobody travels before or after it then | Follower begins wherever the player stands. Adds to decision 108 | Claude |
| 118 | 2026-12-23 | Follower ends after 10 minutes with nobody to follow, 30 minutes in an outpost, or 8 hours | The original waits for ever, and every wait needs a limit | Claude |
| 119 | 2026-12-23 | LDOA does not destroy the bonus items it does not need | It cannot be undone, and would also hit older items of the same kind. They fill about 10 slots | Claude |
| 120 | 2026-12-23 | Zodiac waits. It needs a new command in the injected code, and uses up a scroll in each run | Clients changed by the old version would have to be restarted | Claude |
| 121 | 2026-12-23 | `ValidateAsyncDecodeStr` is found by the text "resultFunc" instead of "codedString" | The original's text finds another function first, which crashes the game at the first dialog of an NPC. Checked in the `Gw.exe` of the user, and the user tried it in the game | Claude |
| 122 | 2026-12-23 | A bot file may give Razah a build of any profession | The original loads a mesmer build on him for Gemstones | Claude |
| 123 | 2026-12-23 | If the quest of Gemstone Stygian or Margonite is in the log already, the run ends with an error. It is not abandoned | As the original. Abandoning it could cost the user progress in the Domain of Anguish | Claude |
| 124 | 2026-12-23 | Gemstones ends as soon as Zhellix is dead | The run is lost then. The original notices it only after the fight | Claude |
| 125 | 2026-12-23 | The bot, its builds, its steps and the log have pages of their own, below the character and its buttons. The settings take the whole right side, with pages for runs and items | Everything was in one column, and open settings left no room for the log. The user wanted a page for the settings, which count for all characters. Start opens the log | User |
| 126 | 2026-12-23 | The categories in the list of bots are closed at first, except the one of the selected bot. A search looks at names, categories and descriptions | There are more than 50 bots. Searching "asura" finds all bots for that title | Claude |
| 127 | 2026-12-23 | Things that are on or off have a switch with the word next to it. Brass is only for what is chosen or pressed next | Buttons that were on looked almost the same as the others | Claude |
| 128 | 2026-12-23 | Start, Take over and Stop are always there and never change places | A second click on Start must not hit Stop | Claude |
| 129 | 2026-12-23 | The search field is written here, with the text input of the system, and the cursor stays at its end | GPUI has no field of its own, and decision 25 leaves out widget libraries | Claude |
| 130 | 2026-12-23 | Foes with the type 0x40000 count as foes everywhere, and idle foes of the simulated game have it | Read in the game: all idle mantids of Wajjun Bazaar have it, so the bot did not see them. `EnemyAgentFilter` of the original leaves them out as spirits of rangers. Such spirits can now be attacked too. 125 to 129 are taken by the new layout of the window | Claude |
| 131 | 2026-12-23 | The page "Build" shows the builds of the selected bot as skill bars, with a description next to the mouse. It stays open when another bot is chosen | As in the original. The user wanted a page of its own for them | User |
| 132 | 2026-12-23 | Pictures and descriptions of skills are not in the repository. The window loads those of the selected bot from the Guild Wars Wiki and keeps them in `data`, in the same files as BotsHub | As in the original. They belong to others | Claude |
| 133 | 2026-12-23 | `ureq` loads them and `md-5` finds their addresses | GPUI has no way to load from the internet by itself. `ureq` needs no other runtime | Claude |
| 134 | 2026-12-23 | The links to general builds on PvX are left out | The descriptions of the bots say what a build needs | Claude |
| 135 | 2026-12-23 | Pulling a foe ends at once if it is close and fights already | `AggroAgent` of the original waits until the foe moves differently, without a limit. In the second run of Mantids two had come before their turn, and the player stood among them for 7 seconds and died | Claude |
| 136 | 2026-12-23 | The page "Steps" shows all steps of a bot, the one it is at, and how long the others took. Those of a campaign are there too, no longer on the page of the bot | The user wanted to see what is done now, as in the campaign | User |
| 137 | 2026-12-23 | The names of the steps of a Python bot are read from the `gw.step` lines of its script before it plays. Those it works out itself show up while it runs, and are kept for the runs that follow | No script has to be changed for it, also none that users wrote | Claude |
| 138 | 2026-12-23 | Lines of the log have a colour for what they are about: steps, answers, turns, the end of a run, warnings and errors. Warnings and errors also have a word | The user wanted to tell them apart | User |
| 139 | 2026-12-23 | One run of Froggy is one dungeon, and the reward is taken right after it | The same as decision 97. The original takes it at the start of the next run. If it fails, the next run takes it here too | Claude |
| 140 | 2026-12-23 | Froggy uses the user's own party. The fixed teams of the original are a variant | For eight of the ten professions the original keeps the party anyway. Voltaic does the same | Claude |
| 141 | 2026-12-23 | Items against the death penalty are a new field of `use`: `morale`. They follow the user's setting for other consumables, and only work in scripts | Froggy, Shards of Orr and later the tunnels need them | Claude |
| 142 | 2026-12-23 | Ministerial Commendations does not look whether Miku has died, like the original. Dying in the kill or while looting is a failed run | The original asks for her in a way that always says no. Dying ends all other farms as failed | Claude |
| 143 | 2026-12-23 | The window looks for running games by itself, at the start and every few seconds. There is no button "Refresh" any more | The user did not want to press it each time. Looking only reads the name of the character | User |
| 144 | 2026-12-23 | Shards of Orr plays with the user's own party, and one run is one dungeon. The fixed team is a variant. Six entries of the original that differ only in their consumables are left out | The same as decisions 139 and 140. Consumables follow the user's settings | Claude |
| 145 | 2026-12-23 | Shards of Orr ends when the quest or a torch is missing | The original goes on, and the door then stays shut until the time is over | Claude |
| 146 | 2026-12-23 | The Fissure of Woe starts without a scroll only in a Pantheon week, when it is free. With a scroll it is a variant, which uses up one in each run | The original notices only after paying. There is no setting for scrolls, so the user chooses it by the variant | Claude |
| 147 | 2026-12-23 | A wipe in the Fissure of Woe ends the run | There is no shrine as far as we know. The original ends at its next check too | Claude |
| 148 | 2026-12-23 | The test bots `farms/first_fight_*.json` are removed. This ends decision 106 | Real bots work in the game now, so they are not needed | User |
| 149 | 2026-12-23 | Programs are in `apps/`, one folder each, and `crates/` holds only what they share. `crates/app` is now `apps/bot`, package `bot` | More programs are planned, such as a launcher and an MCP server | User |
| 150 | 2026-12-23 | The program built from `apps/bot` is still called `rust4gw.exe` | Shortcuts and the instructions for Python bots go on working | Claude |
| 151 | 2026-12-23 | The Underworld is entered like the Fissure of Woe (decision 146), and both share `bots/missions/realm.py` | The same reasons | Claude |
| 152 | 2026-12-23 | The quest The Four Horsemen is left out | It ends an enchantment to teleport. That needs a new command and reading the enchantments of the player. The original leaves it out for most professions | Claude |
| 153 | 2026-12-23 | The Underworld ends when one of its first two quests cannot be taken. Other quests are skipped with a warning, and each has a time limit | The later areas most likely stay closed. The original goes on, or waits for ever. The limits are guesses from its times | Claude |
| 154 | 2026-12-23 | Warden waits until each skill is cast, and only counts foes that fight, move or cast as awake | In the simulated game the original's order kept breaking off its shields. It leaves out idle foes too | Claude |
| 155 | 2026-12-23 | A run of Siege Golems without golems, and one of Focus of Hanaku without Hanaku, has failed | The original counts both as a success, so nobody would notice | Claude |
| 156 | 2026-12-23 | Spirit Slaves with an assassin and Focus of Hanaku look for 5 and 6 adrenaline, as the original does | It most likely means strikes, which the game counts as 25 each. Ported as it is and to be looked at in the first try | Claude |
| 157 | 2026-12-23 | Every new tag builds a zip and makes a release of the same name on GitHub, whatever the tag is called | Asked for by the user | User |
| 158 | 2026-12-23 | The zip has every program in `apps/`, found by its folder, next to `gw-python`, Python and `bots` | The MCP server and the launcher get in without changing the pipeline | Claude |
| 159 | 2026-12-23 | The zip brings Python 3.13.17, checked by its checksum | The version the port is written for, and the last 3.13 that python.org has built for Windows. Newer security fixes need a change to 3.14 | Claude |
| 160 | 2026-12-23 | Barbarous Shore has failed if it does not get to its chest, Wajjun Bazaar if no foe follows, and NF Q8 if the player dies | The original counts these as a success, so nobody would notice. The same as decision 155 | Claude |
| 161 | 2026-12-23 | Barbarous Shore waits until its skills are cast | The same as decision 154 | Claude |
| 162 | 2026-12-23 | If the tank of the Voltaic Spear Farm dies in the wing of Thommis, the run ends without a repeat and the player stays there | The original waits for ever, so that the user can go on by hand | Claude |
| 163 | 2026-12-23 | One run of Am Fah has up to 4 rounds. It does not end its lasting enchantments when only healers are left | The same as decision 97. Ending an enchantment needs a new command, as in decision 152 | Claude |
| 164 | 2026-12-23 | Skills are used by rules in JSON, one file per profession. There are no combos: each skill says what it needs, and the combo point is read from the game | A fixed order breaks as soon as an attack misses, for example while blind | User |
| 165 | 2026-12-23 | The numbers of the combo point are 1 lead, 2 off-hand, 3 dual, as an idea to be checked in the game. The log shows them, and the numbers of each skill | `LastStrike` in `GWA2_Assembly.au3` has no explanation | Claude |
| 166 | 2026-12-23 | A bar for which no profession file has a rule is used from 1 to 8, as before | Only the assassin had a file at first | Claude |
| 167 | 2026-12-23 | Whether a foe blocks is concluded from an attack that gave no combo point | No source is known for reading it | Claude |
| 168 | 2026-12-23 | Skills that move the player somewhere else, and those for running, have `"use": false` | They break off the fight or lead into other groups | Claude |
| 169 | 2026-12-23 | Python bots keep the order of their scripts | Their fights are written for certain builds | Claude |
| 170 | 2026-12-23 | All ten professions have rules, with healing. Heals come before damage, and nobody who needs none is healed | The user tried the assassin in the game and wanted the rest too | User |
| 171 | 2026-12-23 | After a fight the party is healed for up to 20 seconds, or until foes come | The fight ends with the last foe, when the party is often still hurt | Claude |
| 172 | 2026-12-23 | Enchantments on others that cost energy all the time are switched off | It cannot be seen who has them, so they would be given again and again | Claude |
| 173 | 2026-12-23 | Rules for skills of the necromancer whose wiki page could not be read are from memory | They can be corrected in the JSON. The file says so | Claude |
| 174 | 2026-12-23 | Whoever is dead is revived, by the player or the heroes. When no foe is near, the player goes back to the dead for that, up to 2500 away, and waits at most 30 seconds for the next to be revived | Asked for by the user. The numbers are by Claude: a hero without energy must not stop the bot | User |
| 175 | 2026-12-23 | All 16 bot files that were still open are ported, also those that their authors never finished. Their descriptions say so | The user wants all of them, and may remove some later | User |
| 176 | 2026-12-23 | The injected code has version 5, with a command that enters a challenge. Its second number is always 0 | The original leaves whatever an earlier command wrote there, and never sets it | Claude |
| 177 | 2026-12-23 | Entering a challenge is sent once, not again | It is not known what a second one does while the first is pending, and Zodiac pays a scroll per run | Claude |
| 178 | 2026-12-23 | `gw.skills.drop_enchantment` looks whether the enchantment is gone, and tries three times | The original never looks | Claude |
| 179 | 2026-12-23 | Pantheon farms have a variant with a scroll | The original refuses outside of a Pantheon week, but inside it makes no difference | Claude |
| 180 | 2026-12-23 | The Plains Trainer plays on the Isle of the Nameless by default, the Underworld is a variant | The isle is free and can be tried at any time. The original has both, switched to the Underworld | Claude |
| 181 | 2026-12-23 | Tower of Courage fails when there are no rangers, and both Feathers with an assassin when there are no sensali | As decision 155 | Claude |
| 182 | 2026-12-23 | Only model 2038 counts as Brightclaw | The original falls back to the nearest foe and may call that a success | Claude |
| 183 | 2026-12-23 | Feathers with an assassin stops resting when sensali come close | The original rests on for up to 30 seconds while being hit | Claude |
| 184 | 2026-12-23 | Runs are recorded by the crate `gw-record`, which reads through `Game` and sends nothing. The window records on a thread of its own with its own way to the client | It works for JSON bots and scripts alike, and a bot does not wait for it | Claude |
| 185 | 2026-12-23 | Recordings hold the whole party with its heroes, and the time of day at the start | The user is building multiboxing and hero AI, which shall be improved with them too. Several clients can be matched by the time | User |
| 186 | 2026-12-23 | An AI never gets a whole recording. An MCP server in `apps/` will give it short summaries with a size limit | A long run would cost too many tokens | User |
| 187 | 2026-12-23 | Recording is off until the user switches it on | It was not tried in the game yet, and the files are larger than the logs | Claude |
| 188 | 2026-12-23 | The numbers of skills come from the game, in a file of their own type `SkillDetails` | The user wanted them from there and not from other projects. Bots do not need them, so `Skill` stays small | User |
| 189 | 2026-12-23 | The fields behind `Recharge` in the skill table are taken 8 bytes earlier than in the template of the original. If the areas read there are no distances, scaling is left out | The template is 8 bytes longer than the distance between two skills, so it cannot be right. The original never uses these fields | Claude |
| 190 | 2026-12-23 | The program that records and saves the skills is `apps/mcp`, package `mcp`. The MCP server will be in it too | The user wants one program with this name | User |
| 191 | 2026-12-23 | The MCP server works with files only: recordings, `data/skills.json` and `bots`. The user starts bots in the window | An AI cannot do anything in the game by mistake. Starting test runs comes later, and asks the user | Claude |
| 192 | 2026-12-23 | The server saves bots only in `bots/ai`, and only without mistakes in the JSON. It never changes other bots | The working bots stay as they are, and both versions can be compared | Claude |
| 193 | 2026-12-23 | Answers of the server are cut at 12,000 letters. Recordings come as an overview, a few seconds in detail, or a table | A whole recording would cost far too many tokens | Claude |
| 194 | 2026-12-23 | `rmcp` for the MCP server, and `tokio` because it needs it | It is the official library | Claude |
| 195 | 2026-12-23 | A fight in the summary of a run ends when no foe was hurt or died for 4 seconds, and health lost by the party does not count. Skills have two numbers, begun and recharged | With 8 seconds and the party counted, a whole run of several groups was one fight. Neither number has all uses | Claude |
| 196 | 2026-12-23 | Glint's Challenge is ported with its outdated builds, and says so | No newer builds are in the original. An own team works too | Claude |
| 197 | 2026-12-23 | Outcast Halcyon gives Rion the first answer that is offered, and logs all of them | The author did not know the number of the answer and clicked with the mouse at fixed places | Claude |
| 198 | 2026-12-23 | Outcast Halcyon only warns when nothing happens after talking to Rion. The first wave decides | One of the signs of the original is the text of a quest, which cannot be read here | Claude |
| 199 | 2026-12-23 | One run of Zodiac is one round, and begins in the Warren if the player is there. `STAY_IN` in a script names such an outpost | Otherwise each run would cost a scroll | Claude |
| 200 | 2026-12-23 | Zodiac fails without any drinkers, and may take 10 minutes instead of 6 | As decision 155. Here the time counts clearing the bags too | Claude |
| 201 | 2026-12-23 | Assassins and ritualists get the build of the original in the Underworld | The quest The Four Horsemen needs it. All others leave that quest out | Claude |
| 202 | 2026-12-23 | The Four Horsemen is played, though a mistake in the original probably always skips it | What its check of the profession means is clear | Claude |
| 203 | 2026-12-23 | Recall is ended on whichever target the game lists | It is not known whether that is the reaper or the player | Claude |
| 204 | 2026-12-23 | Several clients in one party are a mode of the window, not an app of its own | One program sees all clients, so they need no messages between programs | Claude |
| 205 | 2026-12-23 | A follower reads the client of its leader: map, district, party, position. Nothing is sent to the leader | It finds the leader again after a lost command or a restart | Claude |
| 206 | 2026-12-23 | Followers invited by a bot take the place of its heroes. Heroes that are in the party stay if there is room. A bot that requires its own heroes does not start | The user wants real clients instead of heroes | User |
| 207 | 2026-12-23 | Python bots do not invite followers yet, and say so | Their programs open the client themselves | Claude |
| 208 | 2026-12-23 | Not drawing is off at first, and the window of the game stays visible. The original hides it | So that the first try can go step by step, and the user sees which clients run | Claude |
| 209 | 2026-12-23 | Rust4GW starts further clients by itself, from the settings page "Games". It stores no passwords | The user does not want to use GW Launcher for it | User |
| 210 | 2026-12-23 | The check for a second copy is changed only in the memory of the new client, before it runs. If its code is not there exactly once, the client is ended and an error shown | No file and no other client is touched. The method is that of GW Launcher (GPL-3.0). Our code is written new | Claude |
| 211 | 2026-12-23 | Each client needs its own copy of the game folder | `Gw.dat` cannot be shared | Claude |
| 212 | 2026-12-23 | Number and language of the district are read from places in the public headers of GWToolbox (0x22C, 0x230) | `GetDistrict` in BotsHub uses 0x220, which is probably out of date. To be checked in the game | Claude |
| 213 | 2026-12-23 | The injected code has version 6: challenges and the switch for drawing together | Both were built as version 5 at the same time. A client changed by one of them must not be taken for the other | Claude |
| 214 | 2026-12-23 | Each game that is started from the window has one of three logins: normal, "Portal" (`-provider Portal`, for an ArenaNet account in a copy from Steam) and Steam (`steam_appid.txt` next to the program, and Steam has to run) | Asked for by the user, who does not want to start the game through Steam. The file is the method of GW Launcher, and is taken away again for the other two | User |
| 215 | 2026-12-23 | The Gw.exe in the folder of Steam is not supported if it is older than the installed game. The error says to add the installed one | On the PC of the user the old copy hands over to `C:\Program Files (x86)\GUILD WARS`, the `Path` in the registry. The game started by that still has the check for a second copy | Claude |
| 216 | 2026-12-23 | Elite Tomes is one bot with the professions as variants. `gw.variant()` tells a script which one was chosen | Nine more files would say the same | Claude |
| 217 | 2026-12-23 | The profession of a foe is read from the list of its kinds on the map | The game leaves it empty for the foe itself. Elite Tomes needs it, and rules for skills that count casters use it too | Claude |
| 218 | 2026-12-23 | Buy Materials for Consets only buys, up to 92,500 gold, and leaves the last 7,500 | Crafting never worked in the original and could crash the game. The gold is what the crafting costs | Claude |
| 219 | 2026-12-23 | What scripts learn is kept in `conf/notes`, for all characters together | It holds facts about maps, as in the original. The folder is not in the repository, and no name is in it | Claude |
| 220 | 2026-12-23 | A note that cannot be read is an error and is not overwritten | The user may have edited it by hand | Claude |
| 221 | 2026-12-23 | `NOTICE.md` names the work of others, and is in the zip | The data of the world map is from GWToolboxpp under the MIT licence, which asks for it | Claude |
| 222 | 2026-12-23 | Title Tour is three bots (Vanquisher, Cartographer, both), with the campaigns as variants | 15 entries in one list would be hard to read | Claude |
| 223 | 2026-12-23 | Title Tour begins where the player is, and prepares each town with `gw.travel.prepare_town`: bags, mode and the user's team | The original does so too. It passes many outposts in one run | Claude |
| 224 | 2026-12-23 | When nothing is left to do, Title Tour is refused and not repeated | The original pauses there | Claude |
| 225 | 2026-12-23 | Recorded missions are not played by the Cartographer, only listed | The original has the player for them, but no recordings | Claude |
| 226 | 2026-12-23 | Teams are set up on a page in the settings, for 4, 6 and 8, and can be imported from the party in the game | As in the original. The user missed it most | User |
| 227 | 2026-12-23 | "Play with your team" is chosen per bot. A bot whose file says `required` keeps its own heroes, and the window says so | Its script commands certain heroes. The original offers the switch for every bot | Claude |
| 228 | 2026-12-23 | Teams cannot be changed while a bot that may use them runs | The next run could take a half-made team | Claude |
| 229 | 2026-12-23 | A wrong template code is refused when it is pasted | The original saves any text, and the build is missing later | Claude |
| 230 | 2026-12-23 | The program does not go offline by itself between 22 and 12 o'clock. Offline and Online are switches, and by default nothing is sent | The original does it behind the user's back | Claude |
| 231 | 2026-12-23 | Online sends the status 1 | The original sends 3, which means Away by its own comment | Claude |
| 232 | 2026-12-23 | The code in the game only counts whispers. Neither text nor sender is read, kept or logged | It is enough to flash the taskbar, and the rest is private | Claude |
| 233 | 2026-12-23 | The injected code has version 7 | It has the counter of whispers, the status and opening the storage. Clients changed by an older version have to be restarted | Claude |
| 234 | 2026-12-23 | Drawing turned off is not stored, and is turned on again after the last run and when the window closes | Otherwise the user finds a black game later | Claude |
| 235 | 2026-12-23 | Statistics count from the first step of a run, after the bags were cleared. Gold is the net change, with the chest | In the original, bought items count as found, stored lockpicks as broken, and gold taken out of the chest as income | Claude |
| 236 | 2026-12-23 | Statistics are kept per character on a client, only as long as the program runs. Stopped and refused runs are not counted as runs | As in the original for pauses | Claude |
| 237 | 2026-12-23 | The first change of the default loot settings makes a copy, "My loot settings" | The file that comes with the program stays as it is, for everybody | Claude |
| 238 | 2026-12-23 | Collecting data into SQLite and the field for single AutoIt commands are not ported | Both are for developers. Scripts and recordings of runs cover the need | Claude |
| 239 | 2026-12-23 | A bot can have its own mode, district, consumables, weapon set, use of faction points, item options and loot file. All else is shared | The rest is about the user or the computer, not about the bot | Claude |
| 240 | 2026-12-23 | Options are shared until the user chooses otherwise for a bot. Going back keeps the bot's own ones | The original makes own options at the first change, which is easy to miss | Claude |
| 241 | 2026-12-23 | Presets are copies, one file each in `conf/presets` | Changing the options later must not change a preset | Claude |
| 242 | 2026-12-23 | A `window.json` with a mistake is copied to `window.broken.json` before it is replaced | It holds the options of all bots now | Claude |
| 243 | 2026-12-23 | Recording a bot by playing makes steps in the format of the JSON bots, and no replay of each packet | A replay fails as soon as the world moves differently. Steps can be read and corrected | Claude |
| 244 | 2026-12-23 | Recorded bots are in `conf/bots` | `bots` is replaced by each new version, and `conf` is not in the repository | Claude |
| 245 | 2026-12-23 | The hook for dialogs also notes which answer was clicked, only its number. That code has version 2 | The steps need it. The original captures all packets for that | Claude |
| 246 | 2026-12-23 | What the recorder cannot turn into a step is marked as missing | The user sees where the bot needs help, for example Enter Mission | Claude |
| 247 | 2026-12-23 | `gw-sim` shall get a realistic mode for whole fights, first for the farm Mantids. The simple mode stays for the tests | The user wants to try builds without the game. What it needs is measured in recordings first | User |
| 248 | 2026-12-23 | What recordings tell about foes is kept in `world`: one JSON for each map with places and patrols, and one with the numbers of all foes. Each recorded run adds to them | Asked for by the user. A kind of foe is on many maps, so all of them are in one place, but apart for each map, mode and level: the same foe can be stronger elsewhere | User |
| 249 | 2026-12-23 | These files have no names and no times of players, only a number made from the time, so that no recording counts twice | They can go into the repository, recordings cannot | Claude |
| 250 | 2026-12-23 | The place of a foe is where it was first seen, unless it came running to a fight. Its way is followed until it fights or is hurt | After that it goes where the party is | User |
| 251 | 2026-12-23 | Attack speed and regeneration are read from fields that the original names and never uses | There is no other source in the game. To be checked with the first recording | Claude |
| 252 | 2026-12-23 | Numbers of the wiki are in `known` and `levels.json`, apart from what recordings show. If there is a measured number, it is used | Asked for by the user: start with the wiki, use real numbers as soon as there are some | User |
| 253 | 2026-12-23 | Builds of the player and the heroes are kept in `world/party.json`, with attributes with runes and what the player wears | The simulation needs both sides of a fight | User |
| 254 | 2026-12-23 | Record can be switched on the main page too, next to Repeat | Asked for by the user | User |
| 255 | 2026-12-23 | The numbers of all 2989 skills are built into `gw-sim`, made from `data/skills.json` | Asked for by the user. They are from the game itself, so no other source is needed. What each skill does still has to be written, skill by skill | User |
| 256 | 2026-12-23 | `equipment` of a bot has fields for weapons, insignias, runes and ranks, besides a plain text. What runes and insignias give is in `gw-data` | Asked for by the user: it can be simulated, and the window shows it apart from the description. Alternatives stay in `note`, because a simulation needs one choice. Where the original only gives the ranks, the runes are worked out: 4 more need headgear and a superior rune, 1 more a minor one | User |
| 257 | 2026-12-23 | Worn armor is what lies in the same bag as the weapon in use, if that bag is none of 1 to 21 | The original marks only weapons as equipped, and has no bag for worn armor. To be checked with the next recording | Claude |
| 258 | 2026-12-23 | `mcp world --again` reads all recordings anew. It changes nothing if a recording of a known visit is gone | Numbers that an older version worked out wrongly would stay for ever | Claude |
| 259 | 2026-12-23 | `mcp facts` and `world_facts` answer questions from `world`, and the skill `update-world` keeps it up to date | Asked for by the user: an agent does not have to read the long files | User |
| 260 | 2026-12-23 | No `world/party.json` any more, instead of 253 | The build and the equipment of a bot are in the bot, so they were there twice | User |
| 261 | 2026-12-23 | One file for each kind of foe: `world/foes/<name>/<model>.json`, with `known` and `seen` | Asked for by the user: one long file is hard to read | User |
| 262 | 2026-12-23 | What gear does is only in JSON: `armor`, `weapons`, `runes` and `insignias` in `world/gears`, and in `mods` there `prefixes`, `suffixes`, `inscriptions` and `inherent`. `gw-data` builds them in and has no table of its own any more | Asked for by the user: everything is mapped in JSON files, mods by type. Built in, so that no program can be without them | User |
| 263 | 2026-12-23 | A foe can have `creature`, `weak_to` and `resists` | Asked for by the user. The numbers are in `armor`, by kind of damage; the names help to choose weapons | User |
| 264 | 2026-12-23 | What skills do is in `world/skills`, one file for each profession, one for common skills and one for those of monsters. Each has its costs, its numbers by rank, `does` in fixed words and `strong_against`. Costs that differ from the game are those of the game | Asked for by the user. Only facts in own words with the page as source, no text of the wiki or the game. Read by agents from the pages of the wiki, with a check of every name and number, so a mistake in the meaning is possible: recordings decide | User |
| 265 | 2026-12-23 | A recording has the ground of a map if `world/ground` does not have it yet, and looks 10 times in a second instead of 5 | Asked for by the user: a simulation needs the walls, and the damage of single hits. There is no way in the original to read damage numbers, so it is worked out from the health | Claude |
| 266 | 2026-12-23 | The items of a hero are those in its hands, those that name it as their agent, and those in one bag with them | Asked for by the user, some farms depend on it. The original never reads them, only the fields are in its structures, so a run in the game has to show what comes out | Claude |
| 267 | 2026-12-23 | A recording asks the game for the messages of the server about fights: hits with target, attacker and part of the health, attacks, skills, interrupts, knock downs, cast times and effects. Four functions in the table of the game are replaced by our own, which copy the message and go on with the function of the game. Refused if the table does not have the 0x1E8 kinds that are known, or a function begins in another way. Once hits arrive, health alone is written once in a second | Asked for by the user: use what Py4GW does. The place, the numbers and the order of the values are from the source of Py4GW_Reforged_Native, which has the Apache 2.0 licence. Only these facts were taken, no code. Unknown messages are written with their number, so that they can be explained later | User |
| 268 | 2026-12-23 | Resetting all settings also takes back what was chosen for single bots. Teams, presets, loot files, recorded bots, the progress of campaigns, the selected bot, the chosen game and the list of games with their logins stay | The user made those by hand, or would have to look for them again | Claude |
| 269 | 2026-12-23 | A reset asks first, copies the old settings to `conf/window.before-reset.json`, and is not possible while a bot runs | The options of all bots are in that one file, so a mistake would be costly | Claude |
| 280 | 2026-12-23 | Every foe that the wiki has numbers for gets a file in `world/foes`, and every explorable area, mission and dungeon one in `world/areas`. Only facts, no text of the wiki. With two professions the first counts, the other is in the note | Asked for by the user, so that other maps than those that were recorded can be planned and simulated | Claude |
| 281 | 2026-12-23 | Message 38 counts as an attack that was blocked or missed, although no source names it | In a recorded run 320 attacks of foes began, and 67 hits, 45 stopped ones and 208 of these messages add up to it | Claude |
