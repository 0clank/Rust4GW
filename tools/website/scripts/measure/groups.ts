import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import initSqlJs from "sql.js";
import type { Group } from "./sums";

/** The groups of foes on each map in hard mode. */
export async function groupsOf(home: string): Promise<Map<number, Group[]>> {
  const sql = await initSqlJs({ locateFile: () => createRequire(import.meta.url).resolve("sql.js/dist/sql-wasm.wasm") });
  const db = new sql.Database(await readFile(join(home, "world/world.db")));
  const [answer] = db.exec(`
    SELECT g.map, g.number, g.x, g.y, f.name, 1.0 * sum(k.count) / g.seen, max(EXISTS (SELECT 1 FROM boss b JOIN foe o ON o.id = b.foe WHERE o.name = f.name))
    FROM spawn_group g JOIN spawn_kind k ON k.spawn_group = g.id JOIN seen_foe f ON f.model = k.seen_foe
    WHERE g.hard = 1 AND f.name IS NOT NULL GROUP BY g.id, f.name ORDER BY g.map, g.number`);
  db.close();
  const maps = new Map<number, Map<number, Group>>();
  for (const [map, number, x, y, name, count, boss] of answer?.values ?? []) {
    const groups = maps.get(Number(map)) ?? new Map<number, Group>();
    maps.set(Number(map), groups);
    const group = groups.get(Number(number)) ?? { number: Number(number), x: Number(x), y: Number(y), foes: [] };
    groups.set(group.number, group);
    group.foes.push({ name: String(name), count: Number(count), boss: boss === 1 });
  }
  return new Map([...maps].map(([map, groups]) => [map, [...groups.values()]]));
}
