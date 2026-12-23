// Reads the maps out of world.db. The database is opened in the browser and is not changed.

import initSqlJs, { type Database, type SqlValue } from "sql.js";
import wasm from "sql.js/dist/sql-wasm.wasm?url";
import type { Piece } from "./ground";

export interface Point {
  x: number;
  y: number;
}

export interface Exit extends Point {
  number: number;
}

export interface Npc extends Point {
  id: number;
  name: string | null;
  model: number;
  level: number;
  profession: string | null;
  plane: number;
  looks: number;
  seen: number;
  shop: string | null;
  wares: string[];
  says: string | null;
}

export interface Foe extends Point {
  id: number;
  name: string;
  level: number;
  profession: string | null;
  boss: boolean;
  hard: boolean;
  plane: number;
  looks: number;
  group: number;
  seen: number;
  visits: number;
  walking: boolean;
  appeared: boolean;
  way: Point[];
}

export interface Note extends Point {
  what: string;
  normalLevel: number | null;
  hardLevel: number | null;
  source: string;
}

export interface GameMap {
  id: number;
  name: string;
  region: string | null;
  neighbours: string[];
  pieces: Map<number, Piece>;
  links: [number, number][];
  exits: Exit[];
  npcs: Npc[];
  foes: Foe[];
  notes: Note[];
  runs: Point[][];
}

export interface MapEntry {
  id: number;
  name: string;
  hasGround: boolean;
}

type Row = Record<string, SqlValue>;

export class World {
  private constructor(private readonly db: Database) {}

  static async open(bytes: Uint8Array): Promise<World> {
    if (new TextDecoder().decode(bytes.subarray(0, 15)) !== "SQLite format 3") {
      throw new Error("This file is not an SQLite database.");
    }
    const sql = await initSqlJs({ locateFile: () => wasm });
    const world = new World(new sql.Database(bytes));
    if (world.rows("SELECT name FROM sqlite_master WHERE name IN ('map', 'ground_piece', 'npc', 'spawn')").length < 4) {
      throw new Error("This database has no maps in it. The viewer needs the tables map, ground_piece, npc and spawn.");
    }
    return world;
  }

  private rows(query: string, ...values: SqlValue[]): Row[] {
    const statement = this.db.prepare(query);
    try {
      statement.bind(values);
      const found: Row[] = [];
      while (statement.step()) found.push(statement.getAsObject());
      return found;
    } finally {
      statement.free();
    }
  }

  /** Those with recorded ground come first. */
  maps(): MapEntry[] {
    return this.rows(
      `SELECT m.id, l.name, EXISTS (SELECT 1 FROM ground_piece WHERE map = m.id) AS ground
       FROM map m LEFT JOIN location l ON l.id = m.location ORDER BY ground DESC, l.name`,
    ).map((r) => ({ id: Number(r.id), name: mapName(r), hasGround: r.ground === 1 }));
  }

  load(id: number): GameMap {
    const [about] = this.rows(
      `SELECT m.id, l.name, (SELECT r.name FROM area a JOIN region r ON r.id = a.region WHERE a.location = l.id) AS region
       FROM map m LEFT JOIN location l ON l.id = m.location WHERE m.id = ?`,
      id,
    );
    if (!about) throw new Error(`Map ${id} is not in this database.`);
    return {
      id,
      name: mapName(about),
      region: text(about.region),
      neighbours: this.rows(
        `SELECT DISTINCT l.name FROM map m JOIN area a ON a.location = m.location JOIN area_exit e ON e.area = a.id
         JOIN location l ON l.id = e.leads_to WHERE m.id = ? ORDER BY l.name`,
        id,
      ).map((r) => String(r.name)),
      pieces: new Map(
        this.rows("SELECT * FROM ground_piece WHERE map = ? ORDER BY place", id).map((r) => [
          Number(r.place),
          {
            plane: Number(r.plane),
            top: Number(r.top),
            topLeft: Number(r.top_left),
            topRight: Number(r.top_right),
            bottom: Number(r.bottom),
            bottomLeft: Number(r.bottom_left),
            bottomRight: Number(r.bottom_right),
          },
        ]),
      ),
      links: this.rows("SELECT piece, other FROM ground_link WHERE map = ?", id).map((r) => [Number(r.piece), Number(r.other)]),
      exits: this.rows("SELECT * FROM ground_exit WHERE map = ? ORDER BY place", id).map((r) => ({
        ...point(r),
        number: Number(r.place) + 1,
      })),
      npcs: this.npcs(id),
      foes: this.foes(id),
      notes: this.rows("SELECT * FROM map_note WHERE map = ? ORDER BY id", id).map((r) => ({
        ...point(r),
        what: String(r.what),
        normalLevel: number(r.normal_level),
        hardLevel: number(r.hard_level),
        source: String(r.source),
      })),
      runs: this.ways("SELECT visit AS owner, p.x, p.y FROM visit_point p JOIN visit v ON v.id = p.visit WHERE v.map = ? ORDER BY visit, p.place", id),
    };
  }

  private npcs(map: number): Npc[] {
    const wares = Map.groupBy(
      this.rows("SELECT w.* FROM npc_ware w JOIN npc n ON n.id = w.npc WHERE n.map = ? ORDER BY w.npc, w.place", map),
      (r) => Number(r.npc),
    );
    return this.rows(
      `SELECT n.*, (SELECT text FROM npc_page WHERE npc = n.id AND after IS NULL ORDER BY place LIMIT 1) AS says
       FROM npc n WHERE n.map = ? ORDER BY n.name IS NULL, n.name, n.id`,
      map,
    ).map((r) => ({
      ...point(r),
      id: Number(r.id),
      name: text(r.name),
      model: Number(r.model),
      level: Number(r.level),
      profession: text(r.profession),
      plane: Number(r.plane),
      looks: Number(r.looks),
      seen: Number(r.seen),
      shop: text(r.shop),
      wares: (wares.get(Number(r.id)) ?? []).map((w) => text(w.name) ?? `Item ${w.model}`),
      says: text(r.says),
    }));
  }

  private foes(map: number): Foe[] {
    const ways = Map.groupBy(
      this.rows("SELECT p.* FROM spawn_point p JOIN spawn s ON s.id = p.spawn WHERE s.map = ? ORDER BY p.spawn, p.place", map),
      (r) => Number(r.spawn),
    );
    return this.rows(
      `SELECT s.*, f.name, f.profession, f.boss FROM spawn s JOIN seen_foe f ON f.model = s.seen_foe
       WHERE s.map = ? ORDER BY s.place`,
      map,
    ).map((r) => ({
      ...point(r),
      id: Number(r.id),
      name: text(r.name) ?? `Unnamed foe (model ${r.seen_foe})`,
      level: Number(r.level),
      profession: text(r.profession),
      boss: r.boss === 1,
      hard: r.hard === 1,
      plane: Number(r.plane),
      looks: Number(r.looks),
      group: Number(r.group_number),
      seen: Number(r.seen),
      visits: Number(r.visits),
      walking: r.walking === 1,
      appeared: r.appeared === 1,
      way: (ways.get(Number(r.id)) ?? []).map(point),
    }));
  }

  private ways(query: string, map: number): Point[][] {
    return [...Map.groupBy(this.rows(query, map), (r) => r.owner).values()].map((way) => way.map(point));
  }
}

const point = (r: Row): Point => ({ x: Number(r.x), y: Number(r.y) });
const text = (value: SqlValue | undefined) => (typeof value === "string" && value !== "" ? value : null);
const number = (value: SqlValue | undefined) => (typeof value === "number" ? value : null);
// Towns are kept with the name of their usual version, such as "Kaineng Center Default"
const mapName = (r: Row) => text(r.name)?.replace(/ Default$/, "") ?? `Map ${r.id}`;
