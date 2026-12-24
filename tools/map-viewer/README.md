# Map viewer

Shows the maps in `world.db` in the browser: walkable ground, exits, NPCs, groups of foes with
their patrols, and notes. It only reads the database, and it does not touch the game.

```bash
cd tools/map-viewer
npm install
npm run dev
```

It shows `world/world.db` of the repository. Another one can be chosen on the page or dropped on it.

- Drag to move, scroll to zoom. The keys are the arrows, `+`, `-`, `0` for the whole map and Escape.
- "3D" shows slopes, stairs and bridges with their real height. The right mouse button (or Shift and the left one)
  turns the map, as do Q, E, R and F. It needs recorded heights: go there once with Record on.
- A click on a trader, crafter or collector also shows its wares, with prices where they are recorded.
- A click on a mark shows what is known about it. A click anywhere else shows whether one can stand there.
- "Copy" copies the position as the JSON bots write it, such as `[4950, -16310]`.
- `#239` at the end of the address opens that map.
- A dashed line is the patrol of a group, or the part of it that was seen.
- A brown door is ground that a recording had as closed. It can be open at another time.
- Dark red ground is out of reach: the game keeps ground behind the exits that one cannot get to on this map. It is worked
  out from where NPCs and foes stand, and can be hidden under "Ground out of reach". Doors that are closed are not known.
- Blue ground is a level above or below the main one, such as a bridge.

Tests: `npm test`.
