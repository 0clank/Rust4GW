# Map viewer

Shows the maps in `world.db` in the browser: walkable ground, exits, NPCs, foes with their groups and patrols, the ways the
player went, and notes. It only reads the database, and it does not touch the game.

```bash
cd tools/map-viewer
npm install
npm run dev
```

Copy the database to `public/world.db`, or choose it on the page. It is not in the repository, because it holds recordings of
the user's own runs. `npm run build` copies it from `public` into `dist` too, so do not publish that folder with it.

- Drag to move, scroll to zoom. The keys are the arrows, `+`, `-`, `0` for the whole map and Escape.
- A click on a mark shows what is known about it. A click anywhere else shows whether one can stand there.
- "Copy" copies the position as the JSON bots write it, such as `[4950, -16310]`.
- `#239` at the end of the address opens that map.
- Blue ground is a level above or below the main one, such as a bridge.

Tests: `npm test`.
