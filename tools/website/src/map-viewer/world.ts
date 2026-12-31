// Reads the maps out of world.db. The database is opened in the browser and is not changed.

import type { Database, SqlJsStatic, SqlValue } from "sql.js";
import { CONTINENTS, areaOf, inMap, isIn, onContinent, type Area, type Continent, type Placed } from "./continent";
import { middle, type Piece } from "./ground";
import { heightsOf, unpack, type Landscape } from "./landscape";
import { allLinks, splitAt, splitHeights, type Ground } from "./portal";
import { isKind, type Kind as NpcKind } from "./kinds";
import { OUTPOSTS, placesOf, type About as AboutOutpost } from "./outposts";
import portals from "./portals.json";
import { isMission } from "./missions";
import { levelOf, inOrder, shortName, whatForPlayers, whatOf, whatOutpost, type MapEntry, type What } from "./names";
import { beyondOf, isNear, kindOf, unreachable, type Kind, type Owner } from "./reach";
import type { Heights } from "./relief";
import { WAYS } from "./ways";

export interface Point {
  x: number;
  y: number;
}

export interface Exit extends Point {
  number: number;
  /** It stands in ground that cannot be reached */
  beyond: boolean;
  /** The map behind it, if it is known */
  to: Behind | null;
}

export interface Behind {
  id: number;
  name: string;
  /** Null if it is no town or outpost */
  outpost: AboutOutpost | null;
}

/** A town or an outpost, seen from outside. */
export interface Outpost extends Point, AboutOutpost {
  /** The number of its map */
  map: number;
  /** Its own ground is known. Otherwise it is drawn at its exit, or in the middle of its map */
  isSure: boolean;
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
  /** Where it walks back and forth, or the part of it that was seen */
  patrol: Point[];
  /** Way per second on it */
  speed: number | null;
  /** It walks with the player, so it has no patrol */
  goesAlong: boolean;
  /** Missing if it has no name yet, or if the wiki has nobody of its name on this map */
  wiki: WikiNpc | null;
  kind: NpcKind;
}

/** What the wiki says about an NPC. */
export interface WikiNpc {
  /** What it does, such as `weaponsmith` */
  services: string[];
  wares: WikiWare[];
  quests: WikiQuest[];
  /** Address of its page */
  source: string;
}

export interface WikiQuest {
  name: string;
  /** One gets the quest from this NPC */
  gives: boolean;
  /** Such as `Primary quest`. Null if the wiki does not say it, or for a mission */
  kind: string | null;
  campaign: string | null;
  repeatable: boolean;
  /** One has to go without a party */
  alone: boolean;
  /** The game calls it difficult */
  master: boolean;
  /** What it takes besides the quests before it. Of several professions, one is enough */
  needs: { kind: string; text: string }[];
  /** The classes it is for. Empty if it is for all */
  classes: string[];
  before: string[];
  after: string[];
  steps: string[];
  rewards: { what: string; amount: number; onlyIf: string | null }[];
  /** Address of its page. Null for a mission */
  source: string | null;
}

/** A main quest or mission of a campaign. They come in their order. */
export interface MainQuest {
  campaign: string;
  chapter: string;
  /** Only this class has it. Null if all have it */
  profession: string | null;
  /** True: only for those who began in this campaign. False: only for all others */
  native: boolean | null;
  /** When it is part of the way, if not always */
  onlyIf: string | null;
  quest: WikiQuest;
  /** From whom one gets it. `map` is one where somebody has recorded them, and `npc` their number there */
  givers: { name: string; map: number | null; npc: number | null }[];
}

export interface WikiWare {
  kind: "sells" | "collector" | "crafts" | "armor" | "skill";
  name: string;
  details: string | null;
  gold: number | null;
  /** Items and materials it takes */
  costs: { item: string; amount: number }[];
}

/** Where a party comes back to life after all of it died. */
export interface Shrine extends Point {
  /** It stands beside ground that cannot be reached */
  beyond: boolean;
}

/** One that nobody owns. `x` and `y` are where it was first seen. It walks around. */
export interface Animal extends Point {
  name: string | null;
  model: number;
  level: number;
  /** Whether the wiki lists it as one that can be tamed */
  tameable: boolean;
  seen: number;
  visits: number;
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
  /** The name is worked out from the wiki */
  guessed: boolean;
  level: number;
  profession: string | null;
  boss: boolean;
  plane: number;
  looks: number;
  walking: boolean;
  /** It only came into being when the player was near */
  appeared: boolean;
  /** Above 0: it comes when all of its group with a lower number are dead */
  wave: number;
  /** Where the player stood then. Null if nobody knows */
  player: Point | null;
  group: Group;
}

/** Foes that stand together. `x` and `y` are its middle, on average. */
export interface Group extends Point {
  number: number;
  hard: boolean;
  /** The name of the mission that it is in. Null if it is in none */
  mission: string | null;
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

/** From the list of the bosses with an elite skill. */
export interface Boss extends Point {
  name: string;
  profession: string | null;
  elite: string | null;
  /** It does not come each time */
  seldom: boolean;
  patrols: boolean;
  hardOnly: boolean;
  /** Such as `during Cold as Ice`. Always if there is nothing */
  when: string[];
}

/** A map, or a whole continent with the marks of all its maps. */
export interface GameMap {
  /** Missing for a continent */
  id: number | null;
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
  bosses: Boss[];
  /** Only those of Factions and Nightfall are known */
  shrines: Shrine[];
  /** All of a continent, or the others on the ground of a map */
  outposts: Outpost[];
  animals: Animal[];
  /** Kinds that can be tamed here, with their level. By the wiki, which does not say where they stand */
  tameable: string[];
  /** The ground of a continent. Empty for a map */
  areas: Area[];
  /** Whether the ground was recorded, or comes from the files of the game */
  recorded: boolean;
}

/** The exits of each map by its number, as [x, y]. From GWToolboxpp, see NOTICE.md. */
const PORTALS: Partial<Record<string, number[][]>> = portals;

const portalsOf = (map: number): Point[] => (PORTALS[String(map)] ?? []).map(([x = 0, y = 0]) => ({ x, y }));

/**
 * Where a mission begins that is played on a small part of its ground, with no way to the rest. Grand Court of Sebelkeh is on
 * platforms above the land. From bots/missions/nightfall/grand_court_of_sebelkeh.json.
 */
const BEGINS: ReadonlyMap<number, Point> = new Map([[435, { x: 1456, y: 2767 }]]);

/** An exit in the list of the ways and one of the ground are the same if they are not further apart. */
const SAME_EXIT = 300;

/** A shrine stands beside the ground: 87 to 106 away from it on all maps that were recorded. */
const BESIDE_SHRINE = 200;

type Row = Record<string, SqlValue>;

/** With its pieces split at the exits. */
interface SplitLand extends Landscape {
  ground: Ground;
}

export class World {
  private readonly landscapes = new Map<number, Promise<SplitLand | undefined>>();
  private readonly placed: boolean;
  /** By the number of the recorded NPC */
  private readonly wiki: Map<number, WikiNpc>;
  private readonly kinds: Map<number, NpcKind>;
  /** The numbers of the maps that are missions */
  private readonly missions: ReadonlySet<number>;
  /** The files with the ground of missions that are not played on that of their outpost, by the number that both have */
  private readonly apart: ReadonlyMap<number, number>;

  private constructor(private readonly db: Database, private readonly ground: Database | undefined) {
    this.placed = ground !== undefined && has(ground, "map_place") === 1;
    const apart = ground && has(ground, "mission_ground") === 1 ? rowsOf(ground, "SELECT map, landscape FROM mission_ground") : [];
    this.apart = new Map(apart.map((r) => [Number(r.map), Number(r.landscape)]));
    if (ground && this.placed) addPlaces(db, ground, this.apart);
    const places = this.placed ? rowsOf(db, "SELECT map, what FROM map_place") : [];
    this.missions = new Set([
      ...[...OUTPOSTS].filter(([, { kind }]) => kind === "mission").map(([map]) => map),
      ...places.filter((r) => isMission(text(r.what) as What | null)).map((r) => Number(r.map)),
    ]);
    this.wiki = wikiNpcs(db);
    // A database from before it had them
    const kinds = has(db, "npc_kind") === 1 ? rowsOf(db, "SELECT npc, kind FROM npc_is") : [];
    this.kinds = new Map(kinds.map((r) => {
      const kind = String(r.kind);
      return [Number(r.npc), isKind(kind) ? kind : "others"];
    }));
  }

  /** Opens world.db and, if it is among the files, ground.db with the ground of all maps. The last one of each kind counts. */
  static open(sql: SqlJsStatic, files: Uint8Array[]): World {
    let [db, ground] = [undefined as Database | undefined, undefined as Database | undefined];
    for (const bytes of files) {
      if (new TextDecoder().decode(bytes.subarray(0, 15)) !== "SQLite format 3") throw new Error("This file is not an SQLite database.");
      const opened = new sql.Database(bytes);
      if (has(opened, "landscape") === 1) ground = opened;
      else if (has(opened, "map", "ground_piece", "npc", "spawn_group") === 4) db = opened;
      else throw new Error("This is no world.db, or one from before foes were stored in groups. The viewer needs the tables map, ground_piece, npc and spawn_group.");
    }
    if (!db) throw new Error("A world.db is needed too.");
    return new World(db, ground);
  }

  /** Of databases that are open already. The places of the maps are added to `db`. */
  static of(db: Database, ground: Database): World {
    return new World(db, ground);
  }

  /** Where the parties of recorded runs fought and died on a map, and where loot lay. Fights are in milliseconds. */
  recordedSpots(map: number): RecordedSpot[] {
    // A database from before it had them
    if (has(this.db, "seen_stay", "seen_spot") < 2) return [];
    return this.rows("SELECT recording, hard, what, x, y, amount FROM seen_stay JOIN seen_spot USING (recording) WHERE map = ?", map).map((r) => ({
      ...point(r),
      stay: String(r.recording),
      hard: r.hard === 1,
      what: String(r.what),
      amount: Number(r.amount),
    }));
  }

  /** The main quests of all campaigns. Empty for a database from before it had them. */
  mainQuests(): MainQuest[] {
    if (has(this.db, "wiki_main_quest") === 0) return [];
    const rows = this.rows("SELECT * FROM wiki_main_quest ORDER BY campaign, place");
    const about = wikiQuests(this.db, rows.map((r) => String(r.quest)));
    const givers = Map.groupBy(
      this.rows(
        `SELECT q.quest, w.name, min(n.id) AS npc, n.map FROM wiki_npc_quest q JOIN wiki_npc w ON w.id = q.npc
         LEFT JOIN npc_of_wiki o ON o.wiki_npc = w.id LEFT JOIN npc n ON n.id = o.npc
         WHERE q.gives = 1 AND q.quest IN (SELECT quest FROM wiki_main_quest) GROUP BY q.quest, w.id ORDER BY w.name`,
      ),
      (r) => String(r.quest).toLowerCase(),
    );
    return rows.map((r) => ({
      campaign: String(r.campaign),
      chapter: String(r.chapter),
      profession: text(r.profession),
      native: r.is_native === null ? null : r.is_native === 1,
      onlyIf: text(r.only_if),
      quest: { ...about(String(r.quest)), gives: false },
      givers: (givers.get(String(r.quest).toLowerCase()) ?? []).map((g) => ({ name: String(g.name), map: number(g.map), npc: number(g.npc) })),
    }));
  }

  private rows(query: string, ...values: SqlValue[]): Row[] {
    return rowsOf(this.db, query, ...values);
  }

  /** The ground of a file of the game. Missing if it is not in ground.db. */
  private landscape(file: number): Promise<SplitLand | undefined> {
    let found = this.landscapes.get(file);
    if (!found) {
      const [row] = this.ground ? rowsOf(this.ground, "SELECT * FROM landscape WHERE file = ?", file) : [];
      found = row
        ? unpack({
            west: Number(row.west),
            north: Number(row.north),
            columns: Number(row.columns),
            ground: row.ground as Uint8Array,
            terrain: row.terrain as Uint8Array,
          }).then((land) => {
            const ground = splitAt(land.pieces, land.links, land.exits);
            return { ...land, pieces: ground.pieces, links: allLinks(ground), ground };
          })
        : Promise.resolve(undefined);
      this.landscapes.set(file, found);
    }
    return found;
  }

  /** The file with the ground of a map. Of a mission with another ground than its outpost, it is that of the mission. */
  private fileOf(map: number): number | null {
    const [place] = this.placed ? this.rows("SELECT landscape FROM map_place WHERE map = ?", map) : [];
    return this.apart.get(map) ?? number(place?.landscape);
  }

  /** The ground of the outpost of a mission, if the mission has another one. */
  async outpostOf(map: number): Promise<Pick<GameMap, "pieces" | "beyond"> | null> {
    const [place] = this.apart.has(map) ? this.rows("SELECT landscape FROM map_place WHERE map = ?", map) : [];
    const land = place && (await this.landscape(Number(place.landscape)));
    return land ? { pieces: land.pieces, beyond: this.beyond(Number(place.landscape), land).get(map) ?? new Set() } : null;
  }

  /** Those of which some map can be drawn. */
  continents(): Continent[] {
    if (!this.placed) return [];
    const known = new Set(this.rows("SELECT DISTINCT continent FROM map_place WHERE continent IS NOT NULL").map((r) => Number(r.continent)));
    return CONTINENTS.filter(({ number }) => known.has(number));
  }

  /** The marks of a continent. `unpackAreas` brings its ground. */
  loadContinent({ number, name, bosses }: Continent): GameMap {
    const places = this.rows(
      // The land comes before its towns, so that an area is called like it
      `SELECT p.*, l.name FROM map_place p JOIN map m ON m.id = p.map LEFT JOIN location l ON l.id = m.location WHERE p.continent = ?
       ORDER BY NOT EXISTS (SELECT 1 FROM area a WHERE a.location = l.id AND a.type = 'Explorable area'), p.map`,
      number,
    ).map((r) => ({ ...r, id: Number(r.map), name: mapName({ ...r, id: r.map ?? null }) }) as Row & Placed & { id: number; name: string });
    const areas = [...Map.groupBy(places, (r) => Number(r.landscape))].map(([file, all]) =>
      areaOf(file, all.map(({ id, name }) => ({ id, name })), all[0]!));
    const npcs: Npc[] = [];
    const groups: Group[] = [];
    const notes: Note[] = [];
    const animals: Animal[] = [];
    const shrines: Shrine[] = [];
    const outposts: Outpost[] = [];
    for (const area of areas) {
      const move = <T extends Point>(at: T): T => ({ ...at, x: at.x + area.east, y: at.y + area.north });
      shrines.push(...this.shrines(area.landscape).map((at) => ({ ...move(at), beyond: false })));
      // Until the ground is there, they are at their exits
      const middle = inMap(area, area);
      outposts.push(...this.outposts(area.landscape, undefined, middle).map(move));
      for (const { id } of area.maps) {
        npcs.push(...this.npcs(id).map((npc) => ({ ...move(npc), patrol: npc.patrol.map(move) })));
        notes.push(...this.notes(id).map(move));
        animals.push(...this.animals(id).map(move));
        for (const old of this.groups(id)) {
          const group: Group = { ...move(old), patrol: old.patrol.map(move) };
          group.foes = old.foes.map((foe) => ({ ...move(foe), player: foe.player && move(foe.player), group }));
          groups.push(group);
        }
      }
    }
    return {
      id: null, name, region: null, neighbours: [], pieces: new Map(), links: [], beyond: new Set(), heights: new Map(), exits: [],
      doors: [], npcs, groups, notes, shrines, outposts, animals, tameable: [], areas, recorded: false,
      bosses: this.bosses("p.continent = ?", bosses).filter((boss) => areas.some((area) => isIn(area, boss))),
    };
  }

  /** Unpacks the ground of a continent, one landscape after the other. Stops when `wanted` says no. */
  async unpackAreas({ areas, outposts }: GameMap, wanted: () => boolean) {
    for (const area of areas) {
      const land = await this.landscape(area.landscape);
      if (!wanted()) return;
      if (!land) continue;
      // Only what none of the maps reaches
      const [first = new Set(), ...others] = this.beyond(area.landscape, land).values();
      area.beyond = new Set([...first].filter((place) => others.every((beyond) => beyond.has(place))));
      area.land = land;
      for (const { map, x, y, isSure } of this.outposts(area.landscape, land)) {
        const outpost = outposts.find((one) => one.map === map);
        if (outpost) Object.assign(outpost, { x: x + area.east, y: y + area.north, isSure });
      }
      // Lets the page draw it and answer the mouse
      await new Promise((resolve) => setTimeout(resolve));
    }
  }

  /** What cannot be reached on each of the maps with this ground, as far as their exits tell. */
  private beyond(file: number, land: SplitLand): Map<number, Set<number>> {
    const maps = this.rows(
      "SELECT map, kind FROM map_place WHERE landscape = ? ORDER BY map",
      file,
    ).map((r): Owner => ({
      id: Number(r.map),
      portals: portalsOf(Number(r.map)),
      known: this.bossesOf(Number(r.map)),
      kind: r.kind as Kind,
    }));
    return beyondOf(maps, land.ground, land.exits);
  }

  /**
   * The towns and outposts on this ground, with the X and Y of its maps. Without the ground, or without a known exit in `land`, they
   * are at the exits or at `middle`.
   */
  private outposts(file: number, land: SplitLand | undefined, middle: Point = { x: 0, y: 0 }): Outpost[] {
    const maps = this.rows("SELECT map FROM map_place WHERE landscape = ? ORDER BY map", file).map((r) => Number(r.map));
    const settled = maps.filter((map) => OUTPOSTS.has(map)).map((id) => ({
      id,
      portals: portalsOf(id),
      gates: (WAYS.get(id) ?? []).filter((way) => way.isGate && maps.includes(way.to)),
    }));
    const found = land && settled.length > 0 ? placesOf(settled, land.ground, land.exits) : undefined;
    return settled.flatMap(({ id, portals }) => {
      const about = OUTPOSTS.get(id);
      const { x, y, isSure } = found?.get(id) ?? { ...(portals[0] ?? middle), isSure: false };
      return about ? [{ ...about, map: id, x, y, isSure }] : [];
    });
  }

  /** The map behind an exit. The list of the ways can name another map on the same ground, so what the wiki says counts more. */
  private behind(map: number, exit: Point): Behind | null {
    const ways = (WAYS.get(map) ?? []).map((way) => ({ way, far: Math.hypot(way.x - exit.x, way.y - exit.y) }));
    const [nearest] = ways.filter(({ far }) => far < SAME_EXIT).sort((a, b) => a.far - b.far);
    if (!nearest) return null;
    const { to } = nearest.way;
    const isNextTo = (id: number) => this.rows(
      `SELECT 1 FROM area_exit e JOIN area a ON a.id = e.area JOIN map one ON one.location = a.location JOIN map other ON other.location = e.leads_to
       WHERE (one.id = ?1 AND other.id = ?2) OR (one.id = ?2 AND other.id = ?1) LIMIT 1`,
      map, id,
    ).length > 0;
    const alike = this.placed
      ? this.rows("SELECT o.map FROM map_place p JOIN map_place o ON o.landscape = p.landscape WHERE p.map = ? AND o.map <> ? ORDER BY o.map", to, map).map((r) => Number(r.map))
      : [];
    const linked = [to, ...alike].find(isNextTo);
    // The wiki knows all exits of both, and this one is not among them
    if (linked === undefined && this.hasKnownExits(map) && this.hasKnownExits(to)) return null;
    const id = linked ?? to;
    const [about] = this.rows("SELECT m.id, l.name FROM map m LEFT JOIN location l ON l.id = m.location WHERE m.id = ?", id);
    return about ? { id, name: shortName(mapName(about)), outpost: OUTPOSTS.get(id) ?? null } : null;
  }

  private hasKnownExits(map: number): boolean {
    return this.rows("SELECT 1 FROM map m JOIN area a ON a.location = m.location JOIN area_exit e ON e.area = a.id WHERE m.id = ? LIMIT 1", map).length > 0;
  }

  /** Which kinds of NPCs are in a town or an outpost, by the wiki. */
  npcKindsAt({ page }: AboutOutpost): NpcKind[] {
    // A database from before it had them
    if (has(this.db, "wiki_npc_location", "npc_kind") < 2) return [];
    return this.rows(
      `SELECT k.name FROM npc_kind k WHERE k.name <> 'others' AND k.name IN (
         SELECT w.kind FROM wiki_npc_location n JOIN location l ON l.id = n.location JOIN wiki_npc_is w ON w.wiki_npc = n.npc
         WHERE l.name = ? AND n.only_if IS NULL
       ) ORDER BY k.place`,
      page,
    ).flatMap((r) => (isKind(String(r.name)) ? [String(r.name) as NpcKind] : []));
  }

  /** `which` picks the places. Their X and Y are those of the continent. */
  private bosses(which: string, value: SqlValue): Boss[] {
    // A database from before each boss was stored once
    if (has(this.db, "boss_spawn") === 0) return [];
    const when = Map.groupBy(this.rows("SELECT * FROM boss_spawn_when ORDER BY spawn, place"), (r) => Number(r.spawn));
    return this.rows(
      `SELECT p.x, p.y, w.*, b.name, b.profession, s.name AS skill FROM boss_spawn_point p JOIN boss_spawn w ON w.id = p.spawn
       JOIN boss b ON b.id = w.boss LEFT JOIN skill s ON s.id = w.elite WHERE ${which} ORDER BY b.name, w.id, p.place`,
      value,
    ).map((r) => ({
      ...onContinent(Number(r.x), Number(r.y)),
      name: String(r.name),
      profession: text(r.profession),
      elite: text(r.skill),
      seldom: r.seldom === 1,
      patrols: r.patrols === 1,
      hardOnly: r.hard_only === 1,
      when: (when.get(Number(r.id)) ?? []).map((w) => `${w.relation} ${w.quest}`),
    }));
  }

  /** Those of one map, with its own X and Y. A map without a place on a continent has none. */
  private bossesOf(map: number): Boss[] {
    const [place] = this.placed ? this.rows("SELECT * FROM map_place WHERE map = ? AND continent IS NOT NULL", map) : [];
    if (!place) return [];
    const area = areaOf(Number(place.landscape), [], place as Row & Placed);
    return this.bosses("w.map = ?", map).filter((boss) => isIn(area, boss)).map((boss) => ({ ...boss, ...inMap(area, boss) }));
  }

  maps(): MapEntry[] {
    return this.rows(
      `SELECT m.id, l.name, EXISTS (SELECT 1 FROM ground_piece WHERE map = m.id) AS ground,
         (SELECT count(*) FROM spawn s JOIN spawn_group g ON g.id = s.spawn_group WHERE g.map = m.id) AS foes,
         ${this.placed ? "p.landscape, p.what" : "NULL AS landscape, NULL AS what"}
       FROM map m LEFT JOIN location l ON l.id = m.location ${this.placed ? "LEFT JOIN map_place p ON p.map = m.id" : ""}`,
    ).map((r) => ({
      id: Number(r.id),
      name: shortName(mapName(r)),
      what: text(r.what) as What | null,
      foes: Number(r.foes),
      hasGround: r.ground === 1 || r.landscape !== null || this.apart.has(Number(r.id)),
      landscape: this.apart.get(Number(r.id)) ?? number(r.landscape),
    })).sort(inOrder);
  }

  async load(id: number): Promise<GameMap> {
    const [about] = this.rows(
      `SELECT m.id, l.name, (SELECT r.name FROM area a JOIN region r ON r.id = a.region WHERE a.location = l.id) AS region
       FROM map m LEFT JOIN location l ON l.id = m.location WHERE m.id = ?`,
      id,
    );
    if (!about) throw new Error(`Map ${id} is not in this database.`);
    const map: Omit<GameMap, "beyond" | "exits" | "shrines"> & { exits: (Point & { number: number })[] } = {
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
      notes: this.notes(id),
      doors: [],
      outposts: [],
      bosses: this.bossesOf(id),
      animals: this.animals(id),
      tameable: this.tameable(id),
      areas: [],
      recorded: true,
    };
    const recorded = [...map.npcs, ...map.groups.flatMap((group) => group.foes)];
    // A mission is on other ground than its outpost, where the NPCs are
    const from = recorded.length > 0 ? [...recorded, ...map.bosses] : [];
    const file = this.fileOf(id);
    let beyond: Set<number> | undefined;
    let ground: Ground | undefined;
    if (map.heights.size === 0) {
      const land = file === null ? undefined : await this.landscape(file);
      // It is the same ground as a recorded one, and has heights
      if (land) {
        const exits = land.exits.map((exit, i) => ({ ...exit, number: i + 1 }));
        Object.assign(map, { pieces: land.pieces, links: land.links, heights: heightsOf(land), exits, recorded: false });
        ground = land.ground;
        // In a mission, no portal is an exit
        const begins = BEGINS.get(id);
        if (from.length === 0 && this.apart.has(id)) beyond = begins ? unreachable(ground, [], [begins]) : new Set();
        else if (from.length === 0) beyond = this.beyond(Number(file), land).get(id);
      }
    }
    if (!ground) {
      ground = splitAt(map.pieces, map.links, map.exits);
      const heights = splitHeights(map.heights, map.pieces, ground);
      Object.assign(map, { pieces: ground.pieces, links: allLinks(ground), heights });
    }
    beyond ??= unreachable(ground, map.exits, from);
    const out = beyond;
    const near = [...map.pieces].filter(([place]) => !out.has(place)).map(([, piece]) => piece);
    const doors = this.doors(id, map.pieces, out);
    const land = file === null ? undefined : await this.landscape(file);
    if (file !== null && land) map.outposts = this.outposts(file, land).filter((outpost) => outpost.map !== id);
    const shrines = (file === null ? [] : this.shrines(file)).map((at) => ({ ...at, beyond: out.size > 0 && !isNear(near, at, BESIDE_SHRINE) }));
    return { ...map, beyond: out, doors, shrines, exits: map.exits.map((exit) => ({ ...exit, beyond: out.size > 0 && !isNear(near, exit), to: this.behind(id, exit) })) };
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

  /** Those of a landscape, with its own X and Y. */
  private shrines(landscape: number): Point[] {
    // A database from before there were shrines
    if (has(this.db, "shrine") === 0) return [];
    return this.rows("SELECT x, y FROM shrine WHERE landscape = ? ORDER BY x, y", landscape).map(point);
  }

  private animals(map: number): Animal[] {
    // A database from before there were animals
    if (this.rows("SELECT 1 FROM sqlite_master WHERE name = 'animal_on_map'").length === 0) return [];
    return this.rows("SELECT * FROM animal_on_map WHERE map = ? ORDER BY name IS NULL, name, id", map).map((r) => ({
      ...point(r),
      name: text(r.name),
      model: Number(r.model),
      level: Number(r.level),
      tameable: r.tameable !== null,
      seen: Number(r.seen),
      visits: Number(r.visits),
    }));
  }

  private tameable(map: number): string[] {
    if (has(this.db, "area_animal") === 0) return [];
    return this.rows(
      `SELECT DISTINCT a.name, w.level FROM area_animal w JOIN animal a ON a.id = w.animal JOIN area ON area.id = w.area
       JOIN map m ON m.location = area.location WHERE m.id = ? ORDER BY a.name, w.level`,
      map,
    ).map((r) => `${r.name} (level ${r.level})`);
  }

  private notes(map: number): Note[] {
    return this.rows("SELECT * FROM map_note WHERE map = ? ORDER BY id", map).map((r) => ({
      ...point(r),
      what: String(r.what),
      normalLevel: number(r.normal_level),
      hardLevel: number(r.hard_level),
      source: String(r.source),
    }));
  }

  private heights(map: number): Map<number, Heights> {
    // A database from before there were heights
    if (has(this.db, "ground_height") === 0) return new Map();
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
    const patrols = Map.groupBy(
      has(this.db, "npc_way") ? this.rows("SELECT w.* FROM npc_way w JOIN npc n ON n.id = w.npc WHERE n.map = ? ORDER BY w.npc, w.place", map) : [],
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
      patrol: (patrols.get(Number(r.id)) ?? []).map(point),
      speed: number(r.patrol_speed ?? null),
      goesAlong: r.goes_along === 1,
      wiki: this.wiki.get(Number(r.id)) ?? null,
      kind: this.kinds.get(Number(r.id)) ?? "others",
    }));
  }

  private groups(map: number): Group[] {
    const of = (query: string) => Map.groupBy(this.rows(query, map), (r) => Number(r.spawn_group));
    const foes = of(
      `SELECT s.*, f.* FROM spawn s JOIN spawn_group g ON g.id = s.spawn_group
       JOIN seen_foe f ON f.model = s.seen_foe WHERE g.map = ? ORDER BY s.id`,
    );
    const kinds = of(
      `SELECT k.*, f.name FROM spawn_kind k JOIN spawn_group g ON g.id = k.spawn_group
       JOIN seen_foe f ON f.model = k.seen_foe WHERE g.map = ? ORDER BY k.count DESC, f.name`,
    );
    const sizes = of("SELECT s.* FROM spawn_size s JOIN spawn_group g ON g.id = s.spawn_group WHERE g.map = ? ORDER BY s.foes");
    const patrols = of("SELECT p.* FROM spawn_point p JOIN spawn_group g ON g.id = p.spawn_group WHERE g.map = ? ORDER BY p.place");
    const [about] = this.missions.has(map) ? this.rows("SELECT m.id, l.name FROM map m LEFT JOIN location l ON l.id = m.location WHERE m.id = ?", map) : [];
    const mission = about ? OUTPOSTS.get(map)?.name ?? shortName(mapName(about)) : null;
    return this.rows("SELECT * FROM spawn_group WHERE map = ? ORDER BY number", map).map((r) => {
      const id = Number(r.id);
      const seen = Number(r.seen);
      const group: Group = {
        ...point(r),
        number: Number(r.number),
        hard: r.hard === 1,
        mission,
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
        guessed: isGuess(f),
        level: Number(f.level),
        profession: text(f.profession),
        boss: f.boss === 1,
        plane: Number(f.plane),
        looks: Number(f.looks),
        walking: f.walking === 1,
        appeared: f.appeared === 1,
        wave: Number(f.wave ?? 0),
        player: f.player_x == null ? null : { x: Number(f.player_x), y: Number(f.player_y) },
        group,
      }));
      return group;
    });
  }
}

export interface RecordedSpot extends Point {
  /** The stay on the map that it is from. */
  stay: string;
  hard: boolean;
  what: string;
  amount: number;
}

function rowsOf(db: Database, query: string, ...values: SqlValue[]): Row[] {
  const statement = db.prepare(query);
  try {
    statement.bind(values);
    const found: Row[] = [];
    while (statement.step()) found.push(statement.getAsObject());
    return found;
  } finally {
    statement.free();
  }
}

/** Brings the places of the maps into the copy of world.db in the browser, with the maps that it does not know. */
function addPlaces(db: Database, ground: Database, apart: ReadonlyMap<number, number>) {
  db.run("BEGIN; CREATE TABLE map_place (map INTEGER PRIMARY KEY, landscape, continent, left, top, west, south, east, north, kind, what)");
  // The program has the names without the signs in them: "Beacons Perch" is "Beacon's Perch" in the wiki
  const plain = (name: SqlValue | undefined) => String(name).replace(/ Default$/, "").toLowerCase().replace(/[^a-z0-9]/g, "");
  const known = Map.groupBy(
    rowsOf(db, "SELECT l.id, l.name, a.type FROM location l LEFT JOIN area a ON a.location = l.id ORDER BY a.type IS NULL"),
    (r) => plain(r.name),
  );
  const places = rowsOf(ground, "SELECT * FROM map_place");
  const alike = Map.groupBy(places.filter((r) => whatForPlayers(Number(r.map)) === null), (r) => plain(shortName(String(r.name))));
  const lands = Map.groupBy(places.filter((r) => !OUTPOSTS.has(Number(r.map))), (r) => r.landscape);
  const recorded = new Set(rowsOf(db, "SELECT map FROM spawn_group UNION SELECT map FROM ground_piece").map((r) => Number(r.map)));
  const listed = new Set<string>();
  for (const r of places) {
    const outpost = OUTPOSTS.get(Number(r.map));
    // Some names of the program have mistakes, such as "Amtz Basin"
    const own = levelOf(Number(r.map), String(r.name));
    const name = outpost?.name ?? own.name;
    // The same place under another number, such as a guild hall for a battle
    const place = `${name} ${own.level} ${r.landscape}`;
    if (!outpost && listed.has(place) && !recorded.has(Number(r.map))) continue;
    listed.add(place);
    const same = known.get(plain(name)) ?? [];
    const called = `${same[0]?.name ?? name}${own.level === null ? "" : `, level ${own.level}`}`;
    if (same.length === 0 || own.level !== null) db.run("INSERT OR IGNORE INTO location (name) VALUES (?)", [called]);
    // Each level of a dungeon lies where the dungeon does
    if (own.level !== null && same[0]) {
      db.run("INSERT INTO area (location, region, type, source) SELECT (SELECT id FROM location WHERE name = ?), region, type, source FROM area WHERE location = ? LIMIT 1", [called, same[0].id!]);
    }
    db.run("INSERT OR IGNORE INTO map (id, location) SELECT ?, id FROM location WHERE name = ?", [r.map!, called]);
    const types = new Set(same.map((of) => String(of.type)));
    const others = (alike.get(plain(shortName(String(r.name)))) ?? []).filter((other) => other !== r).map((other) => String(other.name));
    const isSettled = outpost !== undefined && outpost.kind !== "mission";
    const kind = isSettled ? "town" : kindOf(name, types);
    // The only map of a landscape that is no outpost is its land, even if the wiki writes its name differently
    const isLand = !outpost && kind === "town" && lands.get(r.landscape!)?.length === 1;
    db.run("INSERT INTO map_place VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)", [
      r.map!, r.landscape!, r.continent!, r.left!, r.top!, r.west!, r.south!, r.east!, r.north!,
      isLand ? "land" : kind, apart.has(Number(r.map)) ? "mission" : outpost ? whatOutpost(outpost.kind, others, types) : whatForPlayers(Number(r.map)) ?? whatOf(name, others, types) ?? "area",
    ]);
  }
  db.run("COMMIT");
}

/** What the wiki says about each recorded NPC. */
function wikiNpcs(db: Database): Map<number, WikiNpc> {
  // A database from before it had anything about NPCs from the wiki
  if (has(db, "wiki_npc") === 0) return new Map();
  const matched = rowsOf(db, "SELECT npc, wiki_npc FROM npc_of_wiki");
  const of = (table: string, order: string) => Map.groupBy(
    rowsOf(db, `SELECT * FROM ${table} WHERE npc IN (SELECT wiki_npc FROM npc_of_wiki) ORDER BY ${order}`),
    (r) => Number(r.npc),
  );
  const [services, wares, costs, quests] = [
    of("wiki_npc_service", "service"), of("wiki_npc_ware", "place"), of("wiki_npc_ware_cost", "place, item"), of("wiki_npc_quest", "quest"),
  ];
  const about = wikiQuests(db, [...quests.values()].flatMap((all) => all.map((r) => String(r.quest))));
  const known = new Map(rowsOf(db, "SELECT id, source FROM wiki_npc WHERE id IN (SELECT wiki_npc FROM npc_of_wiki)").map((r) => {
    const id = Number(r.id);
    const taken = Map.groupBy(costs.get(id) ?? [], (cost) => Number(cost.place));
    return [id, {
      services: (services.get(id) ?? []).map((s) => String(s.service)),
      wares: (wares.get(id) ?? []).map((w) => ({
        kind: w.kind as WikiWare["kind"],
        name: String(w.name),
        details: text(w.details),
        gold: number(w.gold),
        costs: (taken.get(Number(w.place)) ?? []).map((cost) => ({ item: String(cost.item), amount: Number(cost.amount) })),
      })),
      quests: (quests.get(id) ?? []).map((quest) => ({ ...about(String(quest.quest)), gives: quest.gives === 1 })),
      source: String(r.source),
    }];
  }));
  return new Map(matched.flatMap((r) => {
    const wiki = known.get(Number(r.wiki_npc));
    return wiki ? [[Number(r.npc), wiki] as const] : [];
  }));
}

/** What the wiki says about these quests. */
function wikiQuests(db: Database, names: string[]): (name: string) => Omit<WikiQuest, "gives"> {
  const key = (name: SqlValue | undefined) => String(name).toLowerCase();
  const wanted = new Set(names.map(key));
  // A database from before it had them
  const isKnown = has(db, "wiki_quest") === 1;
  const of = (table: string, order: string, column = "quest") => Map.groupBy(
    isKnown ? rowsOf(db, `SELECT * FROM ${table} ORDER BY ${order}`).filter((r) => wanted.has(key(r[column]))) : [],
    (r) => key(r[column]),
  );
  const quests = of("wiki_quest", "name", "name");
  const classes = has(db, "npc_kind") === 1 ? of("wiki_quest_class", "profession") : new Map<string, Row[]>();
  const [needs, steps, rewards] = [of("wiki_quest_requirement", "place"), of("wiki_quest_step", "place"), of("wiki_quest_reward", "place")];
  const [after, before] = [of("wiki_quest_next", "next"), of("wiki_quest_next", "quest", "next")];
  return (name) => {
    const [quest] = quests.get(key(name)) ?? [];
    const all = (rows: Map<string, Row[]>) => rows.get(key(name)) ?? [];
    return {
      name,
      kind: text(quest?.kind),
      campaign: text(quest?.campaign),
      repeatable: quest?.is_repeatable === 1,
      alone: quest?.is_alone === 1,
      master: quest?.is_master === 1,
      needs: all(needs).map((r) => ({ kind: String(r.kind), text: String(r.needs) })),
      classes: all(classes).map((r) => String(r.profession)),
      before: all(before).map((r) => String(r.quest)),
      after: all(after).map((r) => String(r.next)),
      steps: all(steps).map((r) => String(r.step)),
      rewards: all(rewards).map((r) => ({ what: String(r.reward), amount: Number(r.amount), onlyIf: text(r.only_if) })),
      source: text(quest?.source),
    };
  };
}

/** How many of the tables a database has. */
const has = (db: Database, ...tables: string[]) =>
  rowsOf(db, `SELECT name FROM sqlite_master WHERE type = 'table' AND name IN (${tables.map(() => "?").join()})`, ...tables).length;

const foeName = (r: Row) => text(r.name) ?? `Unnamed foe ${r.seen_foe}`;
/** Whether the name is worked out from the wiki, and not from the game. Older files do not tell. */
const isGuess = (r: Row) => r.name != null && r.is_guess === 1;
const point = (r: Row): Point => ({ x: Number(r.x), y: Number(r.y) });
const text = (value: SqlValue | undefined) => (typeof value === "string" && value !== "" ? value : null);
const number = (value: SqlValue | undefined) => (typeof value === "number" ? value : null);
// Towns are kept with the name of their usual version, such as "Kaineng Center Default"
const mapName = (r: Row) => text(r.name)?.replace(/ Default$/, "") ?? `Map ${r.id}`;
