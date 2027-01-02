# Website

One website for everything about Guild Wars in this repository, with a start page, the same bar on each page, and an address for each tool.
It is one [TanStack Start](https://tanstack.com/start) app with React: `src/routes` has a file for each address, also for those of the server. The
code of a tool is in a folder of `src`, `src/site` is what all of them share, and `server` is what only runs on the server.
`src/site/pages.ts` is the list of the tools. The map, the mode and all filters are in the address, so everything can be shared.

| Address | |
|---|---|
| `/` | The start page, with one search for everything |
| `/build-editor` | [Build editor](#build-editor) |
| `/team-finder` | [Team finder](#team-finder) |
| `/map-viewer` | [Map viewer](src/map-viewer/README.md) |
| `/walk` | [A map on foot](#on-foot) |
| `/route-planner` | [Route planner](#route-planner) |
| `/vanquish-guide` | [Vanquish guide](#vanquish-guide), and `/vanquish-guide/wajjun-bazaar` is that of one map |
| `/farm-finder` | [Farm finder](#farm-finder) |
| `/progress` | [My progress](#progress): what somebody has done and has, and where their team goes next. `/progress?show=missions`, `heroes` and `elites` are the other lists |
| `/shopping-list` | [Shopping list](#shopping-list): what one still needs for a team, and where to get it. `/shopping-list?team=7-hero-paneptitude` is that of a known team, and what follows `/build-editor` in the link of a team works here too |
| `/beginner-path` | [Beginner path](#beginner-path): what a new player does next, from the first area to hard mode. `/beginner-path?from=factions&class=monk` is that of a monk from Factions |
| `/today` | [Today](#today): the Zaishen mission, bounty and vanquish of today. `/today?day=2027-01-02` has those of another day |
| `/nicholas-the-traveler` | [Nicholas the Traveler](#nicholas-the-traveler): what he wants this week, where to farm it, and the way to him. `/nicholas-the-traveler?week=2027-01-04` is the week of that Monday. `/nick-sets` leads there |
| `/leaderboard` | [Leaderboards](#leaderboards): the best teams overall. `/leaderboard/maps` has all maps, `/leaderboard/missions` the missions, and `/leaderboard/wajjun-bazaar?mode=hard` is that of one |
| `/tournament` | [Weekly tournament](#weekly-tournament): enter a team, the ranking, and the finals. `/tournament/2027-01-04` is that of another week |
| `/puzzles` | [Puzzle fights](#puzzle-fights): one boss with one odd rule, and who beats it fastest. `/puzzles/alone` is one of them |
| `/routes` | [Routes](#routes): farms and vanquishes, also those that players have drawn. `/routes/mantids` is one of ours, and `/routes/k3x9mpq2a` a drawn one |
| `/teams` | [Teams](#shared) that people share, and `/teams/k3x9mpq2a` is one of them, with [what players say](#comments) about it. `/shared` leads there |
| `/hero-teams` | [Teams of heroes](#shared) to take along, without a build for the player. `/hero-teams/k3x9mpq2a` is one of them |
| `/builds`, `/hero-builds` | [Builds](#shared) for one character, the player or a hero, and `/builds/k3x9mpq2a` is one of them |
| `/collections` | [Collections](#collections) of teams. `/collections/vanquish-cantha` [comes with the website](#what-comes-with-the-website), and `/collections/k3x9mpq2a` is one of a player |
| `/campaign` | [Campaign](#campaign), and `/campaign/borlis-pass` is one of its quests and missions |
| `/campaign-simulator` | [Campaign simulator](#campaign-simulator): how a new character gets through all of Factions. `/campaign-simulator?class=monk&side=luxon` is that of a monk with the Luxons |
| `/tours` | [Mission tours](#mission-tours): a short film in 3D for each mission, and `/tours/zen-daijun` is that of one |
| `/recordings` | [Send in recordings](#recordings) of the game |
| `/cinema` | [Fight cinema](#fight-cinema): simulated runs in 3D, played and drawn by the computer of the viewer |
| `/account`, `/privacy` | [Accounts](#accounts), and what the website stores |
| `/admin` | [Dashboard](#admins) that only admins can open |
| `/api` | Documentation of the [public API](#public-api), which is below `/api/v1` |
| `/foes`, `/items`, `/pets`, `/npcs`, `/quests` | [Database](#database), and `/items/plague-idol` is the page of one item |

## Start it

Double-click `start.cmd` on Windows, or run in this folder:

```bash
cargo build -p mcp --release   # the simulation, again after each change of it
npm install                    # again after each `git pull`
npm run dev                    # then open http://localhost:5180
```

The pages stay on this computer: nobody else can open them. For a server there is a container: [docs/hosting.md](../../docs/hosting.md).
Its pages simulate in the browser of the visitor. To try that here:

```bash
../web-simulation/build.sh     # on Linux or in WSL
npm run build && npm start   # then open http://localhost:8080
```

What the pages show of foes, items, pets, NPCs, quests and maps is made from `world/world.db` and `world/ground.db` into the folder `prepared`
(`server/database.ts`, `server/prepared.ts`). That takes half a minute, and only happens again after one of the two has changed.

## No page mentions a bot

The website belongs to the community. Our bots only bring data from the game into it, and no page says that there are any: not for visitors, not for
admins, and not in Discord, where ours is "the app". `tests/words.test.ts` reads all texts of `src` and `server` and all routes for it.

- **What bots do** is told as what it is for a player: a farm, a route, the way through a mission. Never say that players made or proved what a bot did.
- **Routes** have the description of their bot, or the one in `server/route-notes.ts` if that is about using the bot. So whoever changes the description
  of a bot that is in there changes the note too.
- **Errors of the simulation** go through `plain` or `whyOf` of `src/site/words.ts` before somebody reads them.
- **Comments, names in the code and this file** may say it. So may the files that the simulation loads, which nobody sees on a page.

## Accounts

Nobody needs one. Who has one keeps the saved teams and ways, heroes, classes, the own build and all that they [tick](#progress) on all devices.
[Better Auth](https://www.better-auth.com) does the sign-in, with Discord or with an email and a password: `server/auth.ts`.

- **Database**: Postgres, with [Drizzle](https://orm.drizzle.team). `server/store/tables.ts` says what is in it. After a change there,
  `npm run migration -- --name <what>` writes the step for the databases that exist, which belongs into the same commit. With `npm run dev` there is
  nothing to install: Postgres runs inside of the server ([PGlite](https://pglite.dev)) and keeps its files in `data/website`.
- **The same on all devices**: pages only know what is in the browser (`src/site/kept.ts`). `src/account/sync.ts` sends what has changed and brings
  what is new. If two devices have changed the same team, both stay, and the second one is called "Spirits (2)".

## Admins

`/admin` shows who has an account, what was opened, simulated and asked for on each day, how the server is, and what needs an admin: reports, a
missing backup, or settings that Coolify does not have yet. Whoever is signed in and writes the code of the server there becomes an admin, and can
make others admins too. With `npm run dev` the code is what the variable `ADMIN_CODE` says.

- **Who may**: each question of `src/admin/calls.ts` goes through `onlyAdmins` of `server/asked.ts`. The page itself has nothing in it.
- **With people**: block, delete, make an admin, confirm an email, and a link for a new password as long as the website cannot send emails. Nobody
  can do that with their own account, so there is always an admin left.
- **With what they share or say about teams**: hide it, or say that a report is not right. All that a blocked user shares or says is hidden too.
- **What is counted**: `server/counting.ts` only knows how often something was asked for on a day. The table `counted` keeps it for 400 days.

## Shared

"Share" in the build editor and in the route planner shows a team or a way to everybody, under the name of the account. Others give it stars, open it
or save a copy. Sharing it again under the same name changes it, and it keeps its stars. The server only takes what the tools can read
(`server/shared.ts`). In the list, each one counts as if two people more had given it 3 stars, so one friend does not make it the best of all.
Whoever reports one tells the admins, who can hide it. Shared ways are among the [routes](#routes).

**Hero teams** at `/hero-teams` are the heroes of a team without the player (`src/shared/heroes.ts`), for any map. "Share only the heroes" is beside
"Share the whole team" in the build editor. Whoever takes one keeps the own build, the map and everything else of the team that is open there, and gets
these heroes instead of the others: `/build-editor?heroes=k3x9mpq2a`. Skills that only players can use are refused. Nobody can say how one went in the
game, and the simulation does not play it, because both depend on what the player does.

**Builds** are for one character: for the player at `/builds`, and for heroes at `/hero-builds` (`src/shared/builds.ts`). "Share this build" is in the
menu beside each member of a team in the build editor. A hero build with a skill that only players can use is refused. Its page puts it on somebody of the
team that is open in the build editor, or on a hero who then joins it: `/build-editor?build=k3x9mpq2a&on=24`, with the number of the hero, or `on=you`.
"Choose a shared build" beside a member opens the list for this class. Its page also has the details (`src/shared/worn.tsx`): health, energy and armor,
what each attribute is made of, the insignia and the rune on each piece of armor, and all weapon sets with their upgrades. Wherever a team is shown,
"Details" beside a member opens the same. In notes, only links to the PvX wiki and the Guild Wars Wiki can be clicked.

### What comes with the website

The teams and builds of the PvX wiki (`server/shared-presets.ts`), the [routes](#routes) of our bots (`server/shared-routes.ts`) and some
[collections](#collections) (`server/our-collections.ts`) are shared by an account called "admin", as if somebody had signed in with it and pressed
"Share": `server/given.ts`. So they can be rated, hidden and taken back like all others.
The teams are for any map: every filter for a map shows them too, and whoever says how one went chooses where. Those whose page leaves it to the player
what to play are [hero teams](#shared).

- **A new version of the website** shares what is new, and changes what is different in it. The table `given` knows what was shared before. What the
  account or an admin has changed or taken back since then stays like that.
- **To sign in with the account**, make a link for its password at `/admin/users`, and use the email `admin@rust4gw.invalid`. Its name can be changed
  at `/account`, and is then at everything that it has shared. If somebody deletes the account, all of this goes with it and does not come back.

## Comments

Whether a team worked for players in the game, beside what the simulation says: on the page of a shared team, and at each team of the
[leaderboards](#leaderboards), also the known ones such as Mesmerway. Whoever is signed in says "It worked" or "It did not work", and can add some words.
`src/comments` has the pages, and `server/comments.ts` the rules.

- **What it belongs to**: the team itself, by what the leaderboards call it, on one map in one mode. So the same team has the same comments wherever it is
  shown. Everybody has one voice for that, and can change it or take it back.
- **After the team has changed**: what was said before stays on the page, below "Before the team was changed", but does not count any more. For that, a
  comment also knows on whose page it was written, and the key of a known team.
- **What is shown**: the count of all, and the names only of those who wrote something. Who has shared the team can say how it went too, and it says so.
- **Against spam**: an account is needed, 20 comments in an hour are the most, and links are refused. Three reports hide a comment until an admin has decided
  at `/admin/reports`. Admins can also hide it right where it is, and all comments of a blocked user are gone.
- **Only in the game**: simulated runs never count here, and the comments change nothing on the leaderboards. They are not in the public API and not in Discord.

## Collections

Several teams in one list with a name, such as "Cheap teams for beginners" (`src/collections`, `server/collections.ts`). Everybody can see one as soon
as it has a team, and only whoever has made it can change it.

- **Two kinds of teams are in it.** A [shared](#shared) team stays that of its owner: if they change it, it changes in the collection, and if they take
  it back, it is gone there too. A team of a leaderboard or a known one is kept as a copy, for the map where it was found.
- **"Add to a collection"** is at each shared team and at each team of a [leaderboard](#leaderboards). In one's own collection there is a search too.
- **"Save all to my teams"** puts them into the build editor of this browser. It never writes over a team: another one of the same name gets a number
  behind it, and one that is there already is left out (`src/collections/take.ts`).
- **Vanquishes can be ticked off** in it. These are the same ticks as in [My progress](#progress).
- **Some come with the website**: "Vanquish all of Cantha" and "All missions of Cantha in hard mode", and the same for the other campaigns
  (`server/our-collections.ts`). The account "admin" [shares them](#what-comes-with-the-website). They have the best team of each leaderboard, name the maps
  that have none yet, and are brought up to date every 10 minutes, until the account changes something in one: from then on that one stays as it is.
  One without any team is not in the list. A new one is a line in `WANTED` there.
- **Order**: those that the most people have saved are first, and then those that were changed last. Admins see what was reported, and can hide a collection.

## Routes

Farms, those of bots and those that people share from the route planner, in one list (`src/community`). It has categories for what to farm, such as
titles, weapons or chests, and a route can be in several. The files of our bots say theirs as `gives`, and the window has the same ones: see
`docs/bot-format.md`. Whoever shares a way chooses one in the route planner. Quests and missions are in the [campaign](#campaign). The page of a route tells it map by map:
some go over several of them. It also says what is done once before the first run, such as out into the area and straight back in, so that everybody who
resigns comes back to that exit, and on which map each later run begins.

The routes of our bots are in `src/community/bots.json`, and the server [shares](#what-comes-with-the-website) what is in there. Nobody writes that file: `python3 scripts/bot-routes/trace.py` plays each bot in a made-up game that only
notes the places, and writes down where it went. Run it again after a bot has changed, which a test finds out. Bots that go wherever something is left to
do, as the cartographer, have no route.

A bot is written with a few places, and in the game it goes around the walls between them. The pictures show that way: the same script asks
`mcp ways` for it, which uses the path finding of the bots on the ground of `world/ground.db`, and writes `src/community/ways.json`. So run it again
after ground of new maps came in too. A way begins at the exit through which the player comes in, if the map before ends at one. After somebody has
taken the player there, and in most missions, nobody knows where that is, and it begins at the first place. The picture says which of the two it is.
A dotted line is where nobody can walk, because the game takes the player on. On a map without ground the lines are straight.

## Campaign

All main quests and missions of the four campaigns in their order (`src/campaign`), with what the quest log says about each. The order and the steps are
from the wiki: `wiki_main_quest` and `wiki_quest_step` of `world/world.db`. Where one of our bots plays a quest or a mission, its way is there too, drawn
like any other route. The ones of `bots/missions` have the name of their mission. For those of `bots/campaign`, `trace.py`
reads out of their dialogs which quests they play, and what is only on the way to one, such as a side quest. A test finds each one that is at no quest.
A step for one class only is shown for this class.

## Campaign simulator

`/campaign-simulator` shows how a new character of any class gets through the whole story of Factions in the simulation, on either side
(`src/campaign-simulator`): the level over the time, and for each step how long it took, what was learned and crafted, and where the party lost.

- **What is there at once**: one story for each class on both sides, in `src/campaign-simulator/results`. `npm run campaign` plays them with
  `target/release/mcp`, which takes about 12 minutes. Play them again after a change of `bots/campaign` or of the simulation.
- **Any other**: without the mercenary heroes, with side quests or with other luck, the viewer plays it, as in the build editor. A browser loads
  about 28 MB for it, the ground of all maps that the steps can lead to, and needs about three minutes and 600 MB of memory. Each step shows up as soon as it is done.
- **The mercenary heroes** are in `mercenaries.json`, in the format of `conf/teams.json`.
- **What is told** about a step comes from `mcp campaign --json`: [campaigns.md](../../docs/campaigns.md).

## Progress

`/progress` has the 136 vanquishes, the 69 missions in both modes, the 31 heroes and 300 elite skills to tick off, and "Where next?" beside them.

- **What one has**: `src/site/owned.ts` keeps it, one list for each kind, and is the only place where pages read and tick it. So an elite that is ticked
  here is ticked on its own page and in the shopping list too. If two devices have ticked something, both count. The heroes are those of the
  [team finder](#team-finder) (`src/team-finder/have.ts`), where one has all of them until one says otherwise.
- **Which there are**: `src/progress/goals.ts` takes the vanquishes and missions from the Zaishen quests of the wiki, which go through all of them. A
  mission counts for the titles of Protector and Guardian only with its bonus or the reward of a master, and the page says so.
- **Where next**: of all that is left, what the chosen team clears most easily, with the fewest deaths, where a lost run is as bad as ten of them. What we
  have [measured](#measured-teams) is there at once, for vanquishes and for missions. For an own team a button plays each place 3 times and the best five
  10 times, in the browser. These runs are on the same shelf as those of the team finder, so nothing is played twice. Where only four or six can go, the
  heroes go that did the most in the larger places. Places without recorded foes are left out, and vanquishes whose
  foes were only met in normal mode, such as Verdant Cascades. The page says how many: `src/progress/next.ts`.

## Shopping list

`/shopping-list` has all elites, other skills, runes and insignias of a team to tick off, with where each is from. It opens with the team of the build
editor. The team finder and the pages of shared teams have a button to it.

- **What a team needs**: `src/shopping-list/wanted.ts`. A skill counts once for all, because heroes can use whatever is unlocked on the account. A rune
  counts for each piece of armor, by who wears it and not by which piece it is in: `gwen.rune-of-vitae` and `gwen.rune-of-vitae.2` in `runes` of
  `src/site/owned.ts`. The armor of the player is another one in each class. What has not been ticked by then keeps its place while one ticks.
- **Where it is from**: `server/sources.ts` makes one small file of it, so that the page does not need the lists of all foes, NPCs and quests: bosses,
  trainers, quests, rune traders, and what a trader wanted for each rune when somebody recorded it. The wiki says of some trainers only in words that
  they also have the skills of others, which is written down there by hand.
- **In which order**: `src/shopping-list/stops.ts` goes to as few maps and towns as possible (`src/database/tour.ts`, as for the elites). A boss that is
  only there in a quest is taken if no other one has the elite.
- **Not on it**: weapons and what is on them, consumables, and points for skills.

## Beginner path

`/beginner-path` tells a new player what to do next, step by step until hard mode, for a start in each of the three campaigns, with two teams on the way.

- **The steps**: `src/beginner/steps.ts`. What they say about the game is from the wiki. Each is ticked off under its slug in the list `steps` of
  `src/site/owned.ts`, so a slug never changes. A step that needs Eye of the North is never "your next step", because the game is sold without it.
- **The teams**: `src/beginner/teams.ts`. The first one has no elites, no runes and no upgrades, and only heroes from Nightfall. The next one has two
  elites and cheap runes. Each class has a build of its own to play with them. What no hero brings is taught by one trainer in Kamadan and one in
  Kaineng Center, and a test looks for that.
- **How they did**: `npm run beginner` plays them with all ten classes in four areas and three missions in normal mode, and writes `src/beginner/results.json`.
  Run it again after a change of the teams, and now and then after changes of the simulation.
- **Reforged Mode**: new characters begin in it. The simulation does not know it, so the page tells what it changes, and says that no number is for it.

## Today

`/today` has the Zaishen mission, bounty and vanquish that are there now, with the map, whom a bounty is on, and a team. The start page and `/today` of
the [bot in Discord](#discord-bot) show them as well.

- **Which ones**: `src/today/rotation.ts` has the three lists of the wiki in their order. They have 69, 66 and 136 quests, so nothing has to be asked
  for each day. New ones come at 16:00 UTC, in summer as well, and the pages say it in the time of the visitor.
- **Where they lead**: `src/today/places.ts` finds the map and the foe. It also has the few that are called otherwise in our database, and bounties
  on several foes. A test looks for all of them.
- **The team**: the best one of the [leaderboard](#leaderboards) of the map, or the one that we have measured there. Where nobody has recorded the foes,
  the page says so and names the best team of all maps or missions. `server/today.ts` puts it together.

## Nicholas the Traveler

`/nicholas-the-traveler` has what Nicholas the Traveler wants this week: the set for all five gifts, who drops it, the farms for it with the solo ones first, and the
way from the nearest outpost to the farm and to him. Below are all 137 weeks with the next date of each.

- **Which ones**: `src/nick/weeks.ts` has the list of the wiki in its order. A new week begins on Monday at 15:00 UTC.
- **What to farm**: some things are not loot, such as a Bowl of Skalefin Soup. `src/nick/made.ts` finds the collector, and the page shows farms for what the
  collector wants.
- **The farms** are of four kinds, and each says which one it is:
  - Those of our bots that are after foes who drop it, with their whole route.
  - Solo farms that worked in the simulation: `npm run nick` sends about 200 builds alone to the recorded places of these foes in normal mode, and writes
    `src/nick/solo.json`. A build is in it if it lived through at least 16 of 20 runs in the end, with other seeds than in the search. All items take
    about two hours. `npm run nick -- "Vermin Hide"` plays only that one. Play them again after changes of the simulation.
  - Those that players have written down in the wikis: `src/nick/known.ts`, in our own words and with a link.
  - If there is none of these, the areas where most of them live.
- **The ways**: `server/nick.ts` goes from exit to exit and looks for the way on the ground of each map. `src/nick/places.ts` has where Nicholas stands, with a star on
  our map and the way to it from the outpost that is nearest to him. Maps that are not in there yet still show the picture of the wiki.

## Leaderboards

Every run that a visitor simulates goes to the server, unless they have turned that off on `/leaderboard`: without an account, and without the names of
the player and the team. The best teams of each map, mission and farm come from that. `src/leaderboard/leaderboard.ts` says what counts.

- **Nobody can invent runs**: the same team with the same seed always plays the same run. So the server plays some runs of the best teams again, at
  random, as a program of its own that gives way to everything else (`server/checks.ts`, `server/player.ts`). A team is on a leaderboard after 5 runs,
  of which 3 were checked. If one ends differently, all unchecked runs of the same visitor are deleted.
- **Nobody can choose the lucky ones**: only runs count that follow on each other, from seed 1 or from seed 1,001. A missing one ends the series.
- **The simulation changes all the time**: each run is kept with the version of the simulation, which stands for the program, the databases, the bots
  and the skills (`server/version.ts`). After a change, the server plays the first two runs of the best teams again. If both end the same,
  all runs of the team belong to the new version too. Until then, or if they do not, the line says "earlier version".
- **"Help simulate"** lets a browser play for others for as long as somebody lets it. `server/work.ts` chooses what: the place with the fewest runs, and
  there first the teams that were good before the simulation has changed, then known and shared teams that nobody has tried, then those that are good
  overall and have hardly played there, then more runs of the best ones, and in the end changes of the best three.
- **Who uses it**: the team finder has the ten best teams of a map that it does not know, and takes the result of a known team from here once there are as
  many runs as we have measured.
- **What stays**: the best 100 teams of each place, and the best teams overall. `tidy` in `server/leaderboard.ts` deletes the others each hour.

### The best teams overall

`/leaderboard?size=6&mode=hard` compares teams on all maps for as many people. `src/leaderboard/overall.ts` has the rules, and
`server/overall.ts` makes the lists.

- **Points**: on each map, the best team has 100, and one that needs twice as long has 50. A death counts as a minute, and a failed run as 30 minutes
  more and 30 seconds for each foe that is left. The points of a team are the average of all maps.
- **Which maps**: those that one clears as a whole. Missions have [their own lists](#missions). A team needs half of them, and one that is missing counts like its worst one.
- **The player**: each team is compared with the build for the player that is in it.
- **Where the results are from**: in hard mode what we have measured ([Measured teams](#measured-teams)), and what visitors simulate once there are as
  many runs and the server has played some of them again. In normal mode there is only what visitors simulate.

With `npm run dev` nothing is sent, because there `mcp simulate` plays.

### Missions

`/leaderboard/missions` has the best team of each mission with its time and reward, and below them the best teams over all missions
(`src/leaderboard/missions.tsx`). The page of one mission also says how the known teams lose it, such as "Master Togo died", and takes the own team into
the build editor, which plays it.

- **Points**: as on maps, but some missions are over in 2 minutes and others take 20. So a death costs 5% of the usual time of the mission, and a
  lost run one and a half times the usual time on top of it: `pricesOfMission` in `src/measured/results.ts`.
- **For as many people**: a list needs two missions for its size. So far only those for 8 have one.
- **Our own runs come first**: `npm run measure -- --missions` lets all known teams play each mission in both modes, as on the maps. They are on
  the leaderboard until visitors have simulated as many runs of the same team (`oursIn` in `server/overall.ts`).
- **"Help in missions"** lets a browser play missions only.

## Public API

Anybody can ask `/api/v1` for maps with their ground, foes, items, NPCs, pets, quests, skills and leaderboards, from any program or website and without an
account. The two databases can be loaded as a whole. `/api` explains each part and lets one try it.

- **Where it is**: `server/api/endpoints.ts` has each part with what one can ask, and `shapes.ts` what it answers. The documentation and
  `/api/v1/openapi.json` are made of these two, and a test compares all answers with them.
- **To add a part**: one more entry in `ENDPOINTS`. What others already use stays as it is: new fields are fine, but whatever would break their
  programs belongs into `/api/v2`.
- **Never in it**: anything about users, not even the name of a shared team. Recorded runs are not in it either.
- **Pictures**: only their addresses in the Guild Wars Wiki.
- **How often**: 600 times in 10 minutes for each address, and 10 databases in an hour.

## Discord bot

`/foe` says what a foe can do, what it drops and where it is, `/team` has the best three teams for a map or a mission, and `/best` those over all maps or all missions, with codes to paste into the game.
`/today` has the Zaishen quests of [today](#today). It is no program of its own: Discord sends each command to `/api/discord`, and `server/discord/bot.ts` checks that it is from there. How to switch it on is
in [hosting.md](../../docs/hosting.md#the-bot-in-discord).

- **What `/team` shows**: the leaderboard of the place, and as long as nobody has simulated there, what we have measured in hard mode.
- **Each day in a channel**: with the address of a webhook, the server writes the Zaishen quests there each day at 16:00 UTC, as soon as they change
  (`server/discord/daily.ts`). The table `counted` remembers that a day was written.
- **To add a command**: one more entry in `COMMANDS` of `server/discord/commands.ts`. Each start of the server tells Discord what there is.
- **Never in it**: how people call their teams, because it writes on the servers of others.

## Recordings

Others can send in what they have recorded with the window, so that maps get into the simulation that we have not recorded. Whoever sends one
in needs an account.

- **Nobody else sees them**: only who has sent one, and the admins, at `/admin/recordings`. They are not in the public API either.
- **On the way**: the browser packs the file, and `server/recordings.ts` unpacks it once to look whether it is a recording and what was played. It
  keeps the packed file in pieces of 1 MB in the table `recording_part`.
- **How much**: 40 MB for one file, packed, 100 files and 500 MB for one person, and 5 GB for all. The numbers are at the top of `server/recordings.ts` and in `src/recordings/recordings.ts`.
- **Into the database of the game**: by hand, see [recordings.md](../../docs/recordings.md#recordings-of-others).

## Contests

What the [weekly tournament](#weekly-tournament) and the puzzles have in common (`src/contest`, `server/contests.ts`): everybody enters one team, and all teams play
the same runs. An account is needed to enter, and not to try.

- **One simulation until the end**: when a contest begins, the server copies the files of the simulation into the database (`server/frozen.ts`, about 12 MB), and everybody
  plays with those, at `/frozen/<name>/`. So a new version of the website changes nothing for a contest. Several contests can share a name. What is in the party
  file of an entry stays as it was entered too. If the party file has something new since then, the older simulation plays without that (`src/contest/older.ts`).
- **The browser plays, and the server checks**: `src/contest/play.ts` plays all runs in the browser. Then the server plays runs again with the same files: all of
  the best entries, so many as the contest says, and 2 of each other one. An entry with one that ends differently is out, and whoever made it can enter again. These checks go
  before those of the leaderboards.
- **Who sees what**: the name of the team, its classes and its runs. What the team is made of is only for whoever has entered it, or everybody would copy the first one.
- **The better team of somebody counts.** If two are as good, it is the one who was first.
- **A new kind of contest** is a `Kind` in `server/kinds.ts`. It says which contests there are, and a `Contest` says what is played, which teams may enter and who is better.
- **An admin** can take away the name of a team, which is then called by who has entered it. The teams of blocked users are gone.
- **A film** of such a run has the id of the contest in its link, `&contest=tournament/2027-01-04`, and is played with the simulation of that contest.

## Weekly tournament

`/tournament` (`src/tournament`, `server/tournament.ts`) is a [contest](#contests) of one week. All times are in UTC here, and the page shows them in the time of the visitor.

| When | What |
|---|---|
| Monday, 16:00 | It begins, on a map or mission in hard mode that the server draws |
| Saturday, 16:00 | Nobody can enter any more, and the server plays the finals |
| Saturday, 20:00 | The quarter-finals are shown |
| Sunday, 16:00 | The semi-finals |
| Sunday, 19:00 | The final |

- **The map**: for 8 people, and one that the best team of our measured ones does in at least 80% of its runs and within 30 minutes. `mapsFor` has the list. None of the last ones is drawn
  again, until half of the others had their turn. A tournament only begins if 2 days are left to enter, so the first one after a Deploy may begin on the next Monday.
- **The result** is the mean of 10 runs, in seconds: a death costs a minute, and a lost run half an hour and 30 seconds for each foe that is left. It is the same as on the leaderboards.
  In Nahpui Quarter 10 runs took a browser with 4 cores 21 seconds.
- **The teams**: no consumables and no summoning stones, and nobody can enter the same skills as somebody else.
- **The finals** are for the best 8, or as many as there are. Whoever wins 2 games goes on, and a draw after 3 goes to the one who was better before. Both teams of a game have the same seed,
  which is drawn only when the server plays it. Otherwise somebody could try teams until one is lucky with it. So the finals cost the server between 14 and 42 runs.
- **Who sees what**: what the teams of the finals are made of is shown from Saturday on. The page does not say how the final ended until the visitor has watched it or asks for it.
- **Watch a game**: `/cinema#tournament=2027-01-04&round=2&duel=0&game=0` plays both runs in the browser of the visitor and shows them beside each other at the same time
  (`src/cinema/race.tsx`). What lies ahead is not on the line of the time, because that would say who wins.
- **Later**: `/tournament/2027-01-04` shows that week. The simulations of the last 4 weeks are kept, and older games cannot be watched any more.

## Puzzle fights

`/puzzles` (`src/puzzles`, `server/puzzles.ts`) has bosses that always stand at the same place, each with an odd rule for the team, such as "no Monk" or "at most 2 heroes".
Each puzzle is a [contest](#contests) of one calendar month, in UTC.

- **A puzzle** is an entry in `PUZZLES` of `src/puzzles/puzzles.ts`: the boss, the map, the outpost that the party comes from, and the rules. A small bot goes straight to the boss, and a mission
  is played by its own bot. What a rule means is in `src/contest/rules.ts`, for the page and for the server. Nobody may bring consumables or summoning stones to any of them.
- **The result**: everybody plays the same 5 runs, with the seeds 1 to 5. A run is won when the boss is dead before the whole party was dead once, and its time is that moment.
  Who wins more runs is better, then who is faster on average, then who has fewer deaths, and then who was first. A puzzle is solved with 5 won runs, and one is enough for the ranking.
- **A month** has one simulation for all puzzles, so an update changes nothing for those who have entered. The next month begins anew. The page shows the best 3 of the month before, whose fights
  one can watch for that long.
- **Each of them can be solved**: `npm run puzzles` plays our team for each one with the program `mcp`, and 40 more runs with other luck. It takes less than a minute, and fails if one is not solved.
  The teams are in `scripts/puzzles/solutions.json`, which the pages do not have, and the times in `src/puzzles/solved.json`, which the pages show as the time to beat.
  `npm run puzzles -- --search alone 5` looks for a better team for 5 minutes, or for the first one for a new puzzle. It prefers one that also wins with other luck.
- **They stay solvable**: `cargo test -p mcp --test puzzles` plays our teams from `apps/mcp/tests/puzzles.json`, which `npm run puzzles` writes. It is a part of the usual checks, so each change of the
  bot or of the simulation shows by itself whether one cannot be beaten any more. A team has to win all 5 runs, or 15 of 20 with other luck. If it does not: search for a better team, and commit
  the three files that changed.
- **A new puzzle** needs a team that solves it, and `since` with the next month: its map is not in the simulation that is kept for this one. Whoever changes the rules or the boss of one gives it
  another `slug`, because its results are kept under that.
- **Who sees what**: nobody else ever sees what a team is made of, unless whoever has made it sends the link to a film.

## Fight cinema

With "Record in 3D" beside "Simulate" in the build editor, the next runs can be watched with "Watch in 3D" under their result. `/cinema` also has a run of
the best team of each mission, and the leaderboard one of each team. The camera follows the fight by itself, goes to bosses and to gates that open, and can
be turned, or led by hand.

- **Who plays it**: the browser of the viewer. A film is only a link with the team, the chance of the run and how long it took (`src/cinema/link.ts`), so
  the server keeps nothing and only sends the simulation and the ground. The same team and chance play the same run until the simulation changes. Then the
  page says that it is another one.
- **What a film is**: the run as always, and with the option `--film` of `mcp simulate` also where everybody was all the time, their health, the shots
  and the gates (`crates/gw-simulate/src/film.rs`). It has no pictures, the page draws them.
- **The switch**: off at first, because recording is more work and more memory for the computer. It is kept with the runs and the chance
  (`src/build-editor/store.ts`). A run that was not recorded is played once more when somebody watches it.
- **What stays in the browser**: the last 20 films, so that they open at once (`src/cinema/play.ts`).
- **Older films**: when the cinema was only for admins, films were sent to the server. Those that are there stay in the tables `film` and `film_part`, only
  admins can open them, and they can delete them at the end of `/cinema`. The copies of the database leave them out.
- **The stage**: `server/stage.ts` reads the ground from `world/ground.db` and the walls from `world/props.db`. Everybody can have them, at `/land/215`,
  and `/land/outpost-424` is the outpost of a mission that is played on another ground. The height of bridges is not in there: `src/cinema/land.ts`
  takes the top of the box that fits.
- **How it is drawn**: with WebGL, without pictures or models of the game. `cast.ts` knows where everybody is, `director.ts` where the camera goes,
  `picture.ts` what is on the stage at a time, and `theatre.ts` draws that. All of it only goes by the time, so one can jump to any place.

## Maps in 3D

`Board` in `src/site/board.tsx` is the map of all pages. One that is told its `land` has a button that switches between 2D and 3D, and the browser keeps
the choice for all maps. The server only sends the land, about 200 KB for a map, and everything is worked out and drawn on the device of the visitor.

- **What is on it** is the same in both. `crowds` are dots in 2D and miniatures in 3D, `paint` is a picture that lies on the ground, such as a heatmap,
  and `marks` are drawn in pixels over it. For them `place.at` tells where a point is, `place.line` and `place.ring` follow the ground, and
  `place.isDeep` tells which of the two it is. `ground` is only drawn in 2D.
- **Small pictures** of a map (`SmallMap`, and `Turnable` for one with more on it) stay still in 2D, so that a page can be scrolled over them. Each has its
  own switch.
- **The map viewer** has an engine of its own. In 3D it draws its marks over the same land, and only the heights until that is there.
- **Continents**: `server/continent-land.ts` puts the heights of all maps together, on a coarser grid and with hills four times as high. It is one
  of the prepared files, at `/land/cantha`. Between the maps it makes the land up, and far from them it is dark.
- **Who leads it**: `opened` hears of the land and of `lead`, with which something else moves the camera, until the visitor moves the map.
- **The program** is in `src/deep/` and is only loaded for the first map in 3D. It draws with the stage of the fight cinema (`theatre.ts`), and only
  when something changes. A page keeps at most four maps in 3D, because browsers do not draw more at once.
- **Bridges** hide what is under them. Whoever knows the plane of something should give it to `place.at`.
- **How high bridges and stairs are** is not in the game's files that we have. `src/cinema/decks.ts` follows them from where they meet the land, from
  one box to the next, and goes evenly where there is none. Nobody stands inside of a platform.

### On foot

`/walk?map=ferndale` is a map on foot, and the button with the walker on each map in 3D opens the same over the whole window (`openWalk` in
`src/walk/open.tsx`), where the map was looked at. `at=x,y` and `turn` (degrees from the north) in the address say where one stands, for links.

- **Where one can walk**: `src/walk/feet.ts` goes from piece to piece of the ground where the game links them, along walls, over bridges or under
  them. It also finds the way to a click. The ground ends at the exits, as the outline of the map does.
- **What one sees**: `src/walk/walker.ts` has the keys, the fingers, the camera behind the walker and each picture. `drawn.ts` draws the names and the
  compass, with the circle in which foes notice somebody.
- **Who is there**: `src/walk/people.ts`, from the same files as the pages of foes and NPCs, and the exits from `connections.txt`.

## Mission tours

The camera flies along a way over a map in 3D, and says at each place what matters there (`src/flight`). The way, the stops and the times are worked out
in the browser once before it begins, so one can jump to any second of it. The visitor can take the map at any time, and the flight waits.

- **Tours** at `/tours` have the way through a mission with its doors and bosses. The server puts them together from the way of our bot, the bosses of
  the database and the words of the wiki (`server/tours.ts`), and each page says how much is known of its mission. A full tour has words that somebody
  has written: `src/flight/told.ts`. For another one, add the mission there with its stops in the order of the way. The tests compare doors and
  times with `world/missions`, and look whether the way comes to each stop.
- **"Fly along the way"** is a button on the maps of the vanquish guide, the routes, the campaign, the farm finder and the route planner. It tells the
  names of the steps, the bosses and the dangers while the camera goes past. `useAlong` in `src/flight/along.tsx` gives it to any other `Board`.
- **Dead ends** into which the way goes and comes back, such as to pull foes, are left out if they are short.

## Checks

```bash
npm run types
npm run build   # what the container shows
npm test
```

## Database

Five lists with a page for every entry, made from `world/world.db`. What stands in the wiki and what was recorded are both in there.

- **Foes**: where each kind stands, its level, health and armor, its skills, and what it drops. With "Elite to capture" the list goes by
  elite skills: which boss has it, when it is there, and the shortest tour for all that your team needs. You can tick those you have.
- **Items**: who drops it, on which map the most of them are, and which collector gives what for it.
- **Pets**: by type, damage, speed, region and level, with what each one can become.
- **NPCs**: traders, collectors, trainers and all others, by what they take, what they give, and for which class.
- **Quests**: all quests and missions, by kind, place, class and reward. The page of one has what to do, what it gives, what it takes, who gives it
  and where, and what comes before and after it. Those of the main story and their step in the [campaign](#campaign) have links to each other, with
  the same name in the address. `server/quest-words.ts` takes the marks of the wiki out of the words, for both of them.

A click on a row opens the map viewer with one question, such as `/map-viewer?drops=plague-idol`: who drops this item, or where is this foe,
this pet or this NPC. It shows one map or the whole continent, and all maps with it. "Details" opens the page of the entry. A quest opens its page
right away, and "Map" shows who gives it. The pictures and the words about skills and items come
straight from the [Guild Wars Wiki](https://wiki.guildwars.com) into the browser of the visitor, and none of them is kept here. The wiki
does not say how often a foe drops something. Exact places are only known on maps that were recorded. Where somebody who gives a quest was not
recorded, its page shows the map and says so, and it also says when we do not have the reward, as for most missions.

## Loading screens

Each page says what it is waiting for, with the size and the time of each file, in the look of the map viewer. `src/site/needs.ts` is the list of what
each page needs. The server sends this screen in place of the page, so it is there before any script is, and `src/site/loading.tsx` goes on with it. If a
file does not come, it says which one, and the page can be tried again. A list, a map or a pane that is filled later shows `LoadingPart`, never only a text.
A new page that loads something adds its files to `needs.ts`. What is not a file of the server goes through `follow` in `src/site/load.ts`.

## What stays in the browser

Teams, simulations, ways, guides and filters are there again the next time. `src/site/kept.ts` keeps all of it, and is the only file that knows where:
`keep` and `readKept` for small things, and a `Shelf` for what the simulation has made. Change the `version` of a shelf when what is on it changes,
such as a line of the simulation. Browsers may throw it away, for example Safari if
[nobody uses the page for a week](https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/), and another device has its own. Only
what belongs to an [account](#accounts) is sent to the server, and only for those who are signed in, and how runs ended for the
[leaderboards](#leaderboards).

## Team finder

Which team clears a map best, of those that somebody can put together: `/team-finder?map=wajjun-bazaar&play=mesmer&without=miku`. The classes one
plays, the heroes and the skills are in the address, and stay in the browser. A hero that is missing is replaced by another one of its class or by a
mercenary, and a class that one does not play by the best build for one's own.

The list is there at once, from the [measured teams](#measured-teams). "Find the best team" plays more in the browser of the visitor: all
teams 3 times, the best 24 ten times, and the best 5 fifty times, other runs than those that were measured. "And change them" goes on from the best one
until somebody stops it: it swaps a build or a skill, and keeps what is surely better. What it played stays in the browser.

## Route planner

Draw a way over a map, say where to pull, fight, use a skill or wait, and see whether a team survives it. A way is the same as a
[bot](../../docs/bot-format.md) that leaves its outpost: each part of a step is one action of it (`src/route-planner/way.ts`), and the
farms of `bots/farms` that are such a way are the examples (`src/route-planner/examples.ts`).

- **Everybody** can save a way, copy a link that carries the whole way with its team, and share it, see [Routes](#routes).
- **Only admins** see "Save as a file", here and at each shared way (`src/route-planner/bot.tsx`). That file is a bot: put it into the folder `conf/bots`
  of Rust4GW, and press Reload in its window. "A file from your PC" under "Open" is only for them too, and opens any other bot that does nothing but
  what the planner knows. Neither is a secret: a shared way is public, and the page that plays it in the simulation makes the same bot.

A way can go over up to 6 maps. A click on an exit, or "Go to Sunqua Vale" under "Add a step", walks there and goes on where one comes out on the
next map. Each map has its own steps and is shown by itself, and while a run is watched, the page follows it from map to map. Exits to outposts
are left out, because a run ends there. Exits come from `crates/gw-data/src/connections.txt`, and `src/route-planner/change.ts` keeps each step on
its map and the exit at the end.

"Try it 20 times" plays the bot in the simulation, in the browser of the visitor, which gets the ground of all maps of the way. Somebody must have
recorded the foes of each of them. Without that, a way can still be drawn and shared, and the page says why it cannot be tried. A click far away
becomes a walk around the walls (`src/route-planner/path.ts`), with the floors that the server makes of `world/ground.db`.

## Vanquish guide

What is dangerous for one's own team on a map in hard mode, and what would help. `/vanquish-guide/wajjun-bazaar` has the teams that are saved in the
build editor, and the known ones. "Play 10 runs" lets the chosen one play in the browser of the visitor, and the guide is made of these runs: the
groups of foes that killed or hurt the team most, the skills that did it, how often it clears the map and in what time. "Try changes" looks for a
better team as the [team finder](#team-finder) does. If the player died and nobody could resurrect, it says so.

### Measured teams

The team finder begins with runs that were made beforehand: all teams of the [PvX wiki](#builds-of-the-pvx-wiki) play each map once, the better
half three times, and the best eight ten times. The start page and the pages of foes show them as well.
On Shing Jea, where parties are smaller, the teams keep the heroes that did the most on the other maps.

The numbers are in `src/measured`, and belong into git. After a change of the simulation or of these teams, make them again on a computer that
has nothing else to do. It takes two hours, and goes on where it was stopped:

```bash
cargo build -p mcp --release
rm -r ../../logs/measured      # the runs from before the change
npm run measure -- --players   # builds for the player, for the team finder
npm run measure                # or for some maps only, by number: npm run measure -- 239 198
npm run measure -- --missions  # half an hour, and for one mission: npm run measure -- --missions 217
npm run measure -- --heat      # two hours, for the heatmaps, see below
```

## Heatmaps

The map viewer has three for each map: where teams die, where fights take the longest, and where the most loot lies. The vanquish guide has the first
two for the own team. The page always says whether they are from simulated runs or from recorded ones:

- **Simulated**: each known team plays each map and mission once in each mode. `npm run measure -- --heat` does that and writes one file for each map
  into `src/measured/heat`. It takes about two hours, goes on where it stopped, and has to be done again after a change of the simulation or of the teams. Numbers of
  maps behind it play only these.
- **Recorded**: `seen_stay` and `seen_spot` in `world/world.db`, from the recordings that were added, without names and times. Loot is only from these,
  because the simulation does not play what foes drop.

The server only has the spots. `src/heat/heat.ts` works out in the browser how much there is around each place, up to 900 away and for one run on average,
and `paint.ts` makes a picture of it, which goes into the `paint` of a [map](#maps-in-3d). A single run that goes badly can make a place hot, so the list of the
hottest places also says in how many runs somebody died there. The address has it in it, such as `/map-viewer?map=drazach-thicket&heat=loot&from=recorded`.

## Farm finder

What gives the most gold items, coins or foes in an hour: a **whole map** in hard mode, a **known farm**, or a way that a
**player** has drawn. Whoever wants "One item" sees whose foes can drop it.

- Whole maps are counted in the recorded runs of `world/world.db`: `seen_run`. Only the sums of a run are on the website, never a recording.
- The known farms are those of our bots among the [routes](#routes). Each is in the list once: `SAME_FARM` in `src/farm-finder/hunts.ts` has the routes that are only another way to
  do one, for another class or a small team. The chosen farm links to them.
- A recorded run in which only a part of a map was killed belongs to the farm of a bot if the map, the number of people and about the time fit.
  Only the mantids have one so far.
- For all others the page says "about", or that it is not known yet. The foes are those that were recorded within earshot of where the route
  fights, or, for a bot that does not say where, those of its kind along its way. The gold items are the part of the player of what so many
  foes drop in the recorded whole maps. That is only for hard mode, because nobody has recorded loot in the other one.
- `src/farm-finder/hunts.ts` has whom each bot is after, which ones do several rounds in one run, and whose foes come in waves. A new bot of
  one of these sorts needs a line there.

## Build editor

A page to put a team for Guild Wars together, the player and up to seven heroes, and to let it play in the simulation.

- **Skills**: all 1,330 that one can put on a bar outside of PvP, with search, filters, drag and drop, and template codes of the game.
- **Attributes and gear**: insignias, runes, headgear, weapons with prefix, suffix and inscription. The page adds up ranks, health, energy
  and armor, and shows where each point comes from.
- **Weapon sets**: up to four for the player, as in the game, and for each one what it is for. See [below](#weapon-sets-and-pets).
- **Pets**: which animal and which evolution, for the player and every hero with a skill that needs one.
- **Food and buffs**: consumables, blessings, summoning stones and the ranks of titles.
- **Simulation**: the team clears a map or plays a mission, in normal or hard mode, once or up to 20 times. The statistics show how it ended
  and why, the way over the map with a replay, and what each member, each skill and each kind of foe did in each fight.
  On the map foes walk as they did in the run. Point at one to see its way and who killed it. Those that other foes killed look different.
  [Everything in detail](#everything-in-detail) has a page of its own.
- **Shared teams and builds**: what other people [share](#shared), and the teams and builds of the PvX wiki among it. "Shared teams" is at the top,
  and "Choose a shared build" in the menu of each member.
- **Open** has the teams that were saved in this browser.

- **Farms**: choose "Mantids" in what is simulated. The bot from `bots/farms` then plays with the party that its file asks
  for, and you can change all of it. It uses each skill by its place on the bar, so the order has to stay. Only the foes that it pulls count.

### The page

The whole team is the table at the top, with one row for each member and all skills in it. Below it are the place on the bar that is chosen,
the list of skills for it, and the member with its attributes and gear. Drag a skill to another place, or to another member to copy it. A right
click takes it off. "Simulate" is always at the top right, and next to it is what is simulated. The results take the place of the team.

On a phone the parts of the page are behind the buttons at the bottom: "Team", "Skills", "Gear", "Buffs" and "Results". What the
mouse shows where it points, a tap shows there, except on buttons.

| Keys | |
|---|---|
| `Ctrl S`, `Ctrl Z`, `Ctrl Y` | Save the team, undo, redo |
| `1` to `8`, `Alt 1` to `Alt 8` | Choose a place on the bar, choose a member |
| `Ctrl Enter` | Simulate |
| Space, left and right, `1` to `9` | In the results: play the replay, the fight before and the next one, choose a run |

Teams are kept in the browser, and "Download" and "Copy link" take them elsewhere.
In the results it also takes the map, the mode, the number of runs and the chance along. The link holds all of that and the server
stores nothing, so whoever opens it sees the same runs played again. After an update of the simulation they can end in another way.

### Where it has its facts from

`server/facts.ts` reads skills, upgrades, weapons, consumables, maps, foes and what every character has by itself, such as health, energy
and attribute points, from `world/world.db`, and heroes and summoning stones from the
tables of `gw-data`. Nothing about the game is written down here a second time.

Pictures, costs and descriptions of skills are shown as the Guild Wars Wiki has them. The browser loads them from there (`src/site/wiki.ts`), and
they are kept neither in this repository nor by the server of the page. Until the wiki has answered, or without it, the page shows initials,
and costs and effects as the database has them. Searching, sorting and the simulation always go by the database.

The map under the results is drawn as in the map viewer: plain ground with an outline. The simulation tells which pieces of ground there are, and
`src/build-editor/outline.ts` finds out where they end.

Which maps, missions and farms can be chosen, `mcp playable` says: those with recorded foes, those with a file in `world/missions`, and bots in
JSON that begin with `leave_outpost`. `src/build-editor/farms.ts` makes the party of such a bot from its `player` and `party`. A new one is there when the page
is loaded again. While the program is not built, the page has the maps of the database, but no missions and farms.

The simulation is `mcp simulate --party FILE --json` on the own computer. On a server it is the same program without its other commands, compiled
to WebAssembly: `src/build-editor/browser.ts` starts a worker (`src/build-editor/player.ts`) for each run that plays at the same time. `plays` in `facts.json` says which of
both it is, and both ways end in the same lines (`src/build-editor/runs.ts`). `src/build-editor/numbers.ts` works out what the simulation is told: ranks, health and energy
with all runes, weapons and food in them. So the numbers on the page are those that are simulated.

### Weapon sets and pets

The first set is for everything that no other set is for. The others are taken for chosen skills, enchantments, all spells, when the energy
is not enough for a skill, in danger (from 50% health down until 75% is reached again), or when a foe is out of reach. Enchantments count as
spells unless another set is for them. Each use and each skill belongs to one set only. "Gear" shows the numbers with the set
that is chosen, and the results of a simulation show how often and how long each one was in the hands.

Heroes have one set, because nothing in the wiki says that they change it. The real bot does not swap yet either, only the simulated player.

The kind of pet decides how often it attacks and with which damage. The damage grows with Beast Mastery, and the evolution changes health and
damage. `docs/decisions.md` (798 and 799) has the rules and where they are from.

### Everything in detail

This page of a simulation has all that is known about it, for all runs, one run or one fight, and for the party or one member:

- **Party**: damage, healing, damage taken, interrupts and deaths of each member, the course over time, and all fights.
- **Skills and recharge**: how often each skill was used and how fast again, its real recharge beside the usual one, and for how much of the
  time in fights it was being used, recharging, not affordable, or ready but not used. Also which skills were interrupted, and with what.
- **Rotation**: each fight as a timeline. For the party the skills of everybody in their order, also those of foes. For one member each skill
  with its recharge, health, energy, weapon sets and all effects. Below it how fights begin, and which skill came after which.
- **Buffs, hexes and conditions**: how much of the time each effect was up, on whom and from whom, for members and kinds of foes.
- **Damage**, **Healing**, **Energy**, **Deaths** and **Foes**: by skill, from whom and to whom, what was too much, the last seconds before
  each death, and how long foes lived.

With more than one run, numbers are the mean, and ± is the standard deviation: how far a run usually is from it. Shares of time only count
time in fights in which the member was alive, or in which foes had noticed the party and lived. Damage of spirits, minions and pets counts for
whoever made them.

`mcp simulate --json` writes down what happened (`crates/gw-simulate/src/details.rs`), `src/build-editor/events.ts` reads it, and `src/build-editor/sums.ts` adds it up.

### Builds of the PvX wiki

`src/build-editor/presets.json` has what the working general builds of the PvX wiki play: skills, attributes, gear and the name of the page, but none of
its texts. After changes there, export the
[category](https://gwpvx.fandom.com/wiki/Category:All_working_general_builds) with
[Special:Export](https://gwpvx.fandom.com/wiki/Special:Export) into a file outside of the repository, and run:

```bash
npm run presets -- FILE
```

It tells what it could not read, and what a page leaves open. Teams are described in words there, so `scripts/pvx/teams.ts` says who is in
them, `scripts/pvx/sets.ts` which other weapon sets and pets the pages name, and `scripts/pvx/pages.ts` what else was read by hand. The tests
check that the game would take each of them. The server [shares](#what-comes-with-the-website) what is in the file, and the
leaderboards and the team finder know these teams by their names there.

### What the game would not allow

Two elite skills, a rune of another profession, more than 200 attribute points and so on are marked, but can be simulated all the same.
Weapons, shields and focus items without the [rank that they need](https://wiki.guildwars.com/wiki/Requirement) are allowed. The page says
how much less they are worth, and the simulation counts it, also when the rank changes during a fight.
The page counts with characters of level 20 who have done both quests for attribute points, and titles have their highest rank
until somebody chooses another one.
