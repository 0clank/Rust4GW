// Reads the maps out of world.db. The database is opened in the browser and is not changed.

import initSqlJs, { type Database, type SqlValue } from "sql.js";
import wasm from "sql.js/dist/sql-wasm.wasm?url";
import { middle, type Piece } from "./ground";
import { isNear, unreachable } from "./reach";
import type { Heights } from "./relief";

export interface Point {
  x: number;
  y: number;
}

export interface Exit extends Point {
  number: number;
  /** It stands in ground that cannot be reached */
  beyond: boolean;
}

/** A level of the ground that was closed at some time. */
export interface Door extends Point {
  plane: number;
  /** It stands in ground that cannot be reached */
  beyond: boolean;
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
  wares: Ware[];
  says: string | null;
}

/** Something a shop has. */
export interface Ware {
  name: string | null;
  /** Which rune, insignia or color it is, because the game calls many of them the same */
  exactly: string | null;
  model: number;
  /** As the game has it, such as 27 for a sword */
  kind: number;
  /** So many are sold at once */
  pieces: number;
  /** Lowest and highest gold for them. Null if it is not known, or if gold is not all it costs */
  price: [number, number] | null;
}

export interface Foe extends Point {
  name: string;
  level: number;
  profession: string | null;
  boss: boolean;
  plane: number;
  looks: number;
  walking: boolean;
  appeared: boolean;
  group: Group;
}

/** Foes that stand together. `x` and `y` are its middle, on average. */
export interface Group extends Point {
  number: number;
  hard: boolean;
  /** How far the middle was from there in a visit, on average */
  varies: number;
  seen: number;
  visits: number;
  /** As they stood in one visit with the usual number of them */
  foes: Foe[];
  /** On average of all visits, because the game can choose other kinds each time */
  kinds: { name: string; level: number; average: number }[];
  sizes: { foes: number; visits: number }[];
  patrol: Point[];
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
  /** The pieces that cannot be reached, such as those behind an exit */
  beyond: Set<number>;
  /** Of the pieces. Empty if they were not recorded */
  heights: Map<number, Heights>;
  exits: Exit[];
  doors: Door[];
  npcs: Npc[];
  groups: Group[];
  notes: Note[];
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
    if (world.rows("SELECT name FROM sqlite_master WHERE name IN ('map', 'ground_piece', 'npc', 'spawn_group')").length < 4) {
      throw new Error("This is no world.db, or one from before foes were stored in groups. The viewer needs the tables map, ground_piece, npc and spawn_group.");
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
    const map = {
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
      links: this.rows("SELECT piece, other FROM ground_link WHERE map = ?", id).map((r): [number, number] => [Number(r.piece), Number(r.other)]),
      heights: this.heights(id),
      exits: this.rows("SELECT * FROM ground_exit WHERE map = ? ORDER BY place", id).map((r) => ({
        ...point(r),
        number: Number(r.place) + 1,
      })),
      npcs: this.npcs(id),
      groups: this.groups(id),
      notes: this.rows("SELECT * FROM map_note WHERE map = ? ORDER BY id", id).map((r) => ({
        ...point(r),
        what: String(r.what),
        normalLevel: number(r.normal_level),
        hardLevel: number(r.hard_level),
        source: String(r.source),
      })),
    };
    const from = [...map.npcs, ...map.groups.flatMap((group) => group.foes)];
    const beyond = unreachable(map.pieces, map.links, map.exits, from);
    const near = [...map.pieces].filter(([place]) => !beyond.has(place)).map(([, piece]) => piece);
    const doors = this.doors(id, map.pieces, beyond);
    return { ...map, beyond, doors, exits: map.exits.map((exit) => ({ ...exit, beyond: beyond.size > 0 && !isNear(near, exit) })) };
  }

  private doors(map: number, pieces: Map<number, Piece>, beyond: Set<number>): Door[] {
    // A database from before there were doors
    if (this.rows("SELECT 1 FROM sqlite_master WHERE name = 'door'").length === 0) return [];
    return this.rows("SELECT plane FROM door WHERE map = ? ORDER BY plane", map).flatMap((r) => {
      const plane = Number(r.plane);
      const of = [...pieces].filter(([, piece]) => piece.plane === plane);
      const at = middle(of.map(([, piece]) => piece));
      return at ? [{ ...at, plane, beyond: of.every(([place]) => beyond.has(place)) }] : [];
    });
  }

  private heights(map: number): Map<number, Heights> {
    // A database from before there were heights
    if (this.rows("SELECT 1 FROM sqlite_master WHERE name = 'ground_height'").length === 0) return new Map();
    return new Map(
      this.rows("SELECT * FROM ground_height WHERE map = ?", map).map((r) => [
        Number(r.piece),
        { columns: Number(r.columns), all: JSON.parse(String(r.heights)) as (number | null)[] },
      ]),
    );
  }

  private npcs(map: number): Npc[] {
    // A database from before they were told apart
    const isNamed = this.rows("SELECT 1 FROM sqlite_master WHERE name = 'ware_exactly'").length > 0;
    const wares = Map.groupBy(
      this.rows(
        `SELECT w.*, ${isNamed ? "(SELECT exactly FROM ware_exactly e WHERE e.npc = w.npc AND e.place = w.place)" : "NULL"} AS exactly
         FROM npc_ware w JOIN npc n ON n.id = w.npc WHERE n.map = ? ORDER BY w.npc, w.place`,
        map,
      ),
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
      wares: (wares.get(Number(r.id)) ?? []).map((w) => {
        const [least, most] = [number(w.least_price), number(w.most_price)];
        return {
          name: text(w.name),
          exactly: text(w.exactly),
          model: Number(w.model),
          kind: Number(w.kind),
          pieces: Number(w.pieces),
          price: least !== null && most !== null ? [least, most] : null,
        };
      }),
      says: text(r.says),
    }));
  }

  private groups(map: number): Group[] {
    const of = (query: string) => Map.groupBy(this.rows(query, map), (r) => Number(r.spawn_group));
    const foes = of(
      `SELECT s.*, f.name, f.profession, f.boss FROM spawn s JOIN spawn_group g ON g.id = s.spawn_group
       JOIN seen_foe f ON f.model = s.seen_foe WHERE g.map = ? ORDER BY s.id`,
    );
    const kinds = of(
      `SELECT k.*, f.name FROM spawn_kind k JOIN spawn_group g ON g.id = k.spawn_group
       JOIN seen_foe f ON f.model = k.seen_foe WHERE g.map = ? ORDER BY k.count DESC, f.name`,
    );
    const sizes = of("SELECT s.* FROM spawn_size s JOIN spawn_group g ON g.id = s.spawn_group WHERE g.map = ? ORDER BY s.foes");
    const patrols = of("SELECT p.* FROM spawn_point p JOIN spawn_group g ON g.id = p.spawn_group WHERE g.map = ? ORDER BY p.place");
    return this.rows("SELECT * FROM spawn_group WHERE map = ? ORDER BY number", map).map((r) => {
      const id = Number(r.id);
      const seen = Number(r.seen);
      const group: Group = {
        ...point(r),
        number: Number(r.number),
        hard: r.hard === 1,
        varies: Number(r.varies),
        seen,
        visits: Number(r.visits),
        foes: [],
        kinds: (kinds.get(id) ?? []).map((k) => ({ name: foeName(k), level: Number(k.level), average: Number(k.count) / Math.max(1, seen) })),
        sizes: (sizes.get(id) ?? []).map((s) => ({ foes: Number(s.foes), visits: Number(s.visits) })),
        patrol: (patrols.get(id) ?? []).map(point),
      };
      group.foes = (foes.get(id) ?? []).map((f) => ({
        ...point(f),
        name: foeName(f),
        level: Number(f.level),
        profession: text(f.profession),
        boss: f.boss === 1,
        plane: Number(f.plane),
        looks: Number(f.looks),
        walking: f.walking === 1,
        appeared: f.appeared === 1,
        group,
      }));
      return group;
    });
  }
}

const foeName = (r: Row) => text(r.name) ?? `Unnamed foe ${r.seen_foe}`;
const point = (r: Row): Point => ({ x: Number(r.x), y: Number(r.y) });
const text = (value: SqlValue | undefined) => (typeof value === "string" && value !== "" ? value : null);
const number = (value: SqlValue | undefined) => (typeof value === "number" ? value : null);
// Towns are kept with the name of their usual version, such as "Kaineng Center Default"
const mapName = (r: Row) => text(r.name)?.replace(/ Default$/, "") ?? `Map ${r.id}`;
