# Map viewer

Shows the maps in `world.db` in the browser: walkable ground, exits, NPCs, groups of foes with
their patrols, and notes. It only reads the database, and it does not touch the game.

It is a page of the website, at `/map-viewer`: how to start it is in the [README](../../README.md) of that. The address has the map in it, such
as `/map-viewer?map=wajjun-bazaar`.

It shows `world/world.db` of the repository, and the ground of the maps nobody recorded from `world/ground.db`. Other
files can be chosen on the page or dropped on it. While the files are on their way, the page shows how far each of them is,
and Escape stops it.

The field at the top left finds a map by its name, its number or what it is, such as `nahpui`, `265` or `mission`. Layers are on the
left, and what is on the map is on the right. On a phone, they open below the map with the buttons at the bottom.

The buttons below the field show all maps of a continent beside each other. From far away they have their towns, and small dots for
recorded foes. From closer there are also NPCs, shrines, and the bosses with an elite skill:

- `?map=cantha` at the end of the address opens Cantha. The others are `tyria`, `elona`, `torment` and `mists`.
- A click shows which map is there, its own X and Y for a bot, and buttons that open the map.
- Light ground can be walked on. The faint one is out of reach on all maps with this ground, worked out as on a
  single map.
- Bosses come from a list, and their places are only about right. Those in dungeons are missing.

Towns and outposts are green, with a castle, a house or a sword for the outpost of a mission. Missions are round with a golden ring,
and the others have corners. They are on the continents and on each map that shares its ground with some:

- A click shows the campaign, the region and which kinds of NPCs the wiki knows there, and a button opens the outpost as a map.
  Its NPCs are there as soon as somebody has recorded them.
- The list is `crates/gw-data/src/outposts.txt`, from the wiki. The Deep and Urgoz's Warren are missing, because the game has
  no place for them on a continent.
- An outpost is drawn in the middle of its own ground (`outposts.ts`). "Only about right" stands at the few whose ground
  could not be told from the rest. These are at their exits.
- Exits say which map or outpost is behind them, and open it. This comes from `crates/gw-data/src/connections.txt`, corrected
  with what the wiki says about the map. Those that neither of them knows have no name.

In the list, "area", "mission", "town" and "outpost" say what a map is, and the one with recorded foes comes first. A "mission outpost"
is one whose mission has another number, or is not in the database. On a map that is a mission, this also stands above its region.
Some missions of Nightfall are played on another ground than that of their outpost, which has the same number. The map is that of the
mission then, and the outpost is on its continent. Guild halls and arenas have a number for each kind of battle, and are in the list once.
A map without foes has a button to the one on the same ground that has some.

- Drag to move, scroll to zoom. The keys are the arrows, `+`, `-`, `0` for the whole map, `3` for 3D, Escape, and `Ctrl F` to find a map.
- What can be walked on is one plain color with a light outline, and bridges and stairs are blue. "Foes" on the right counts each kind, and
  each click on one goes to the next that stands on the map.
- "3D" shows slopes, stairs and bridges with their real height. The right mouse button (or Shift and the left one)
  turns the map, as do Q, E, R and F. Without recorded
  heights, those of `ground.db` are used, in which bridges and stairs have none.
- Each kind of NPC has a symbol of its own, such as merchants, collectors or storage. The signs above them tell which
  quests start there: a gold `!` for a main quest, a blue `!` for a side quest, and the letters of a class (a star for
  several) for quests that only this class can do, in gold if it is a main quest. `?` means that a quest goes on or ends there.
- Everything can be switched on and off on the left, each kind by itself or all together. An NPC stays as long as its kind
  or one of its signs is switched on. The signs can be limited to one class. The page remembers all of this.
- A click on an NPC also shows what the wiki says about it: what a collector wants and gives, what merchants and crafters
  sell or make and what it costs, the skills of a trainer, and quests. Long lists open with a click. What traders have, with
  their prices, comes from recordings.
- Each quest of an NPC opens with a click: whether it is a main quest, who can do it, what comes before and after it,
  what to do, and the reward. All of it is from the wiki.
- "Main quests" shows the main quests and missions of a campaign in their order, for the class one picks. Those whose
  NPC was recorded have a button that shows where it stands.
- A click on a mark shows what is known about it. A click anywhere else shows whether one can stand there.
- "Copy" copies the position as the JSON bots write it, such as `[4950, -16310]`.
- `#239` at the end of the address opens the map with this number. `#cantha` works too: links from before have it like that.
- Another mode in the bar at the top shows only the foes of that mode.
- A dashed line is the patrol of a group of foes or of an NPC, or the part of it that was seen. It has the color of the mark. A
  click on an NPC tells how fast it walks, or that it walks along with the player.
- Foes in a mission have a golden ring, and switches of their own on the left, because the area of the same name can have others on
  the same ground. A click tells the mission.
- A hollow purple foe is not there from the beginning, and a purple triangle marks its group. With "!" it is an ambush: the foe
  only appeared when the player was near, and a click shows where the player stood then. With "+" it comes when others of its
  group are dead. If the other foes are hidden, the groups with a switched on triangle stay on the map.
- A white cross on blue is a resurrection shrine. Only those of Factions and Nightfall are known, and a few of them may be missing.
- A paw is an animal that nobody owns, where it was first seen. A click tells whether it can be tamed. Where none is
  recorded, the list on the right names those that the wiki knows on the map.
- A brown door is ground that a recording had as closed. It can be open at another time.
- Dark red ground is out of reach: the game keeps ground behind the exits that one cannot get to on this map. It is worked
  out from where NPCs and foes stand, and can be hidden under "Ground out of reach".
  Pieces of ground that lie on both sides of a portal are split there (`portal.ts`).
  Where nobody is recorded, it is worked out from the known exits (`portals.json`) and bosses of the map. If these do not tell which
  side is the right one, as in missions, only ground behind an exit is red.
- Blue ground is a level above or below the main one, such as a bridge.
- "Heatmap" at the top left shows where teams die, where their fights take the longest, or where the most loot lies, in simulated or in recorded runs. The
  scale tells how much each color is for one run, the corner at the bottom says it for the place under the mouse, and the list on the right has the five
  hottest places. It goes by the mode in the bar at the top, and is missing on maps that nobody has played. How it is made is in the
  [README of the website](../../README.md#heatmaps).
