// The foes, items, pets and NPCs of world/world.db for the pages of the database, and the ground of each map from above.

import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import initSqlJs, { type Database, type SqlValue } from "sql.js";
import type { Skill } from "../src/build-editor/facts";
import { farmsOf, mapRows, ranked } from "../src/farm-finder/farms";
import { areaOf, CONTINENTS, inMap, onContinent, type Placed } from "../src/map-viewer/continent";
import { isOfTheNorth, shortName } from "../src/map-viewer/names";
import { WAYS } from "../src/map-viewer/ways";
import { OUTPOSTS } from "../src/map-viewer/outposts";
import connections from "../../../crates/gw-data/src/connections.txt?raw";
import { World, type GameMap } from "../src/map-viewer/world";
import { QUEST_NAMES } from "../src/site/quests";
import { outpostGround, slugOf, type Entrance, type Files, type Floor, type FoeOf, type Foes, type Found, type Group, type ItemOf, type MapOf, type NpcOf, type Outline, type OutpostGround, type PetOf, type PlaceOf, type QuestKind, type QuestOf, type Ware } from "../src/site/data";
import { namesOfSkills, readSkills, SKILL_INFO } from "./facts";
import { floorOf, outlineOf, walkedOn } from "./outline";
import { WALKED } from "./ours";
import { said, stepSaid } from "./quest-words";
import { sourcesFrom } from "./sources";
import { readStory } from "./story";

type Row = Record<string, SqlValue>;

function rows(db: Database, sql: string): Row[] {
  const [answer] = db.exec(sql);
  return (answer?.values ?? []).map((values) => Object.fromEntries(answer!.columns.map((name, at) => [name, values[at]!])));
}

const text = (value: SqlValue | undefined) => (value === null || value === undefined || value === "" ? null : String(value));
const number = (value: SqlValue | undefined) => (value === null || value === undefined ? null : Number(value));

/** Rows by the number in one of their columns. */
const by = (all: Row[], column: string) => Map.groupBy(all, (row) => Number(row[column]));

/** With the second part only if there is one, so that nothing is sent that says nothing. */
const pair = <T,>(first: T, second: string | null): [T, string?] => (second === null ? [first] : [first, second]);

/** Gives out addresses. A page of the wiki has a name of its own, so its name helps where two things are called the same. */
function slugs() {
  const taken = new Set<string>();
  return (...names: string[]): string => {
    const wanted = names.map(slugOf).filter((it) => it !== "");
    const last = wanted.at(-1) ?? "unnamed";
    let slug = wanted.find((it) => !taken.has(it));
    for (let at = 2; slug === undefined; at++) if (!taken.has(`${last}-${at}`)) slug = `${last}-${at}`;
    taken.add(slug);
    return slug;
  };
}

/** The exits of outposts by the maps that they lead to. In the list, each line counts in both directions. */
export function entrancesFrom(list: string): Map<number, Entrance[]> {
  const ends = list
    .split("\n")
    .filter((it) => /^\d/.test(it))
    .map((it) => it.trim().split(" ").map(Number) as [number, number, number, number, number, number])
    .flatMap(([map, x, y, other, otherX, otherY]) => [
      { map, out: [x, y] as [number, number], to: other, back: [otherX, otherY] as [number, number] },
      { map: other, out: [otherX, otherY] as [number, number], to: map, back: [x, y] as [number, number] },
    ]);
  const all = new Map<number, Entrance[]>();
  for (const { map, out, to, back } of ends) {
    const outpost = OUTPOSTS.get(map);
    if (!outpost || OUTPOSTS.has(to)) continue;
    const own = all.get(to) ?? [];
    // Some outposts have two exits side by side
    if (!own.some((it) => it.outpost === map)) all.set(to, [...own, { outpost: map, name: outpost.name, out, back }]);
  }
  return all;
}

/** `https://wiki.guildwars.com/wiki/Am_Fah_Marksman` is the page "Am Fah Marksman". */
const pageOf = (source: SqlValue | undefined) => decodeURIComponent(String(source).split("/wiki/")[1] ?? "").replaceAll("_", " ");

function readMaps(db: Database, world: World): MapOf[] {
  const regions = by(
    rows(db, "SELECT m.id, r.name, r.campaign FROM map m JOIN area a ON a.location = m.location JOIN region r ON r.id = a.region ORDER BY a.id"),
    "id",
  );
  const lies = new Map(rows(db, "SELECT * FROM map_place WHERE continent IS NOT NULL").map((it) => [Number(it.map), it]));
  const foes = by(rows(db, "SELECT g.map, g.hard, count(*) AS count FROM spawn s JOIN spawn_group g ON g.id = s.spawn_group GROUP BY 1, 2"), "map");
  const give = slugs();
  const entrances = entrancesFrom(connections);
  return world.maps().map(({ id, name, what, hasGround }) => {
    const outpost = OUTPOSTS.get(id);
    const [region] = regions.get(id) ?? [];
    const place = lies.get(id);
    const { east, north } = place ? areaOf(id, [], place as Row & Placed) : { east: 0, north: 0 };
    const count = (hard: number) => Number(foes.get(id)?.find((it) => it.hard === hard)?.count ?? 0);
    return {
      id,
      slug: give(name, `${name} ${what ?? id}`, `${name} ${id}`),
      name,
      what,
      region: text(region?.name) ?? outpost?.region ?? null,
      campaign: text(region?.campaign) ?? outpost?.campaign ?? (isOfTheNorth(id) ? "Eye of the North" : null),
      continent: CONTINENTS.find((it) => it.number === place?.continent)?.key ?? null,
      foes: { normal: count(0), hard: count(1) },
      hasGround,
      at: place ? [Math.round(east), Math.round(north)] : null,
      ...(foes.has(id) && entrances.has(id) ? { from: entrances.get(id)! } : {}),
    };
  });
}

/** Gives each location a number, and tells which map it is. Of several with its name, the one with foes. */
function placesFrom(db: Database, maps: MapOf[]) {
  const names = new Map(rows(db, "SELECT id, name FROM location").map((it) => [Number(it.id), shortName(String(it.name)).replace(/ \(outpost\)$/, "")]));
  const mapsOf = by(rows(db, "SELECT id, location FROM map WHERE location IS NOT NULL"), "location");
  const regions = by(rows(db, "SELECT a.location, r.name, r.campaign FROM area a JOIN region r ON r.id = a.region ORDER BY a.id"), "location");
  const known = new Map(maps.map((it) => [it.id, it]));
  const byName = Map.groupBy(maps, (it) => it.name.toLowerCase());
  const places: PlaceOf[] = [];
  const at = new Map<number, number>();
  const most = (all: MapOf[]) => all.toSorted((a, b) => b.foes.normal + b.foes.hard - a.foes.normal - a.foes.hard)[0];
  const placeAt = (location: SqlValue | undefined): number => {
    const id = Number(location);
    let place = at.get(id);
    if (place === undefined) {
      const name = names.get(id) ?? "Unknown";
      const own = (mapsOf.get(id) ?? []).flatMap((it) => known.get(Number(it.id)) ?? []);
      const map = most(own) ?? most(byName.get(name.toLowerCase()) ?? []);
      const [region] = regions.get(id) ?? [];
      place = places.push({
        name,
        map: map?.id ?? null,
        region: text(region?.name) ?? map?.region ?? null,
        campaign: text(region?.campaign) ?? map?.campaign ?? null,
      }) - 1;
      at.set(id, place);
    }
    return place;
  };
  return { places, placeAt };
}

/** The names of the pictures by the pages that they are on. */
const readPictures = (db: Database) => new Map(rows(db, "SELECT * FROM wiki_picture").map((it) => [String(it.source), String(it.file)]));

function readFoes(db: Database, maps: MapOf[]): Foes {
  const pictures = readPictures(db);
  const { places, placeAt } = placesFrom(db, maps);
  const known = new Map<number, number>();
  // What is good for the one who uses it does not count
  const harms = by(
    rows(db, `
      SELECT skill, what, of, area FROM skill_effect
      WHERE what IN ('damage', 'knock_down', 'condition', 'life_stealing', 'health_loss', 'more_attack_damage') AND target IS NOT 'self' ORDER BY skill, place`),
    "skill",
  );
  const harmOf = (skill: number) => {
    const all = harms.get(skill) ?? [];
    // Consume Soul takes health from one target, and does damage only to creatures around it
    const area = all.find((it) => it.area !== null && it.what === all[0]!.what)?.area;
    const does = [...new Set(all.flatMap((it) => (it.what === "knock_down" ? ["knock_down"] : it.what === "condition" && it.of ? [String(it.of)] : [])))];
    return { ...(area ? { area: String(area) } : {}), ...(does.length > 0 ? { does } : {}) };
  };
  const skills = rows(db, "SELECT * FROM skill WHERE id IN (SELECT skill FROM foe_skill UNION SELECT elite FROM boss_spawn) ORDER BY id").map((it, index) => {
    known.set(Number(it.id), index);
    return { name: String(it.name), profession: text(it.profession), elite: it.elite === 1, type: String(it.type), isForPlayers: it.list !== "monster", ...(it.activation ? { cast: Number(it.activation) } : {}), ...harmOf(Number(it.id)) };
  });
  const of = (sql: string) => by(rows(db, sql), "foe");
  const levels = of("SELECT * FROM foe_level ORDER BY foe, place");
  const has = of("SELECT * FROM foe_skill ORDER BY foe, place");
  const stands = of("SELECT * FROM foe_location");
  const drops = of("SELECT d.*, i.name FROM wiki_drop d JOIN wiki_item i ON i.id = d.item ORDER BY i.kind IS NULL, i.name");
  const armies = of("SELECT * FROM foe_army ORDER BY army");
  const armor = of("SELECT * FROM foe_armor ORDER BY damage_type");
  const armorLevels = of("SELECT * FROM foe_armor_level");
  const weak = of("SELECT * FROM foe_weakness ORDER BY damage_type");
  const ranks = of("SELECT * FROM foe_attribute ORDER BY rank DESC, attribute");
  const spots = of(
    `SELECT f.foe, g.map, g.hard, s.level, s.x, s.y FROM spawn s JOIN spawn_group g ON g.id = s.spawn_group
     JOIN seen_foe f ON f.model = s.seen_foe WHERE f.foe IS NOT NULL ORDER BY g.map, g.hard, s.id`,
  );
  const healths = of(
    `SELECT f.foe, u.level, u.value, sum(u.count) AS count FROM seen_usual u JOIN seen_foe f ON f.model = u.model
     WHERE u.measure = 'max_health' AND u.hard = 1 AND f.foe IS NOT NULL GROUP BY 1, 2, 3 ORDER BY u.level, count DESC`,
  );
  const seconds = of("SELECT foe, secondary FROM seen_foe WHERE foe IS NOT NULL AND secondary IS NOT NULL");
  const bosses = of(
    `SELECT b.foe, w.id, w.map, w.hard_only, w.seldom, p.x, p.y, m.* FROM boss_spawn_point p JOIN boss_spawn w ON w.id = p.spawn
     JOIN boss b ON b.id = w.boss JOIN map_place m ON m.map = w.map WHERE b.foe IS NOT NULL AND m.continent IS NOT NULL ORDER BY w.id, p.place`,
  );
  const elites = of("SELECT DISTINCT b.foe, w.elite FROM boss_spawn w JOIN boss b ON b.id = w.boss WHERE b.foe IS NOT NULL AND w.elite IS NOT NULL");
  const when = by(rows(db, "SELECT * FROM boss_spawn_when ORDER BY spawn, place"), "spawn");
  const give = slugs();

  const foes = rows(db, "SELECT * FROM foe ORDER BY name, id").map((it): FoeOf => {
    const id = Number(it.id);
    const all = (table: Map<number, Row[]>) => table.get(id) ?? [];
    const own = all(has).map((row) => pair(known.get(Number(row.skill))!, text(row.only_if)));
    // The list of the bosses knows some elite skills that the page of the foe does not have
    const more = all(elites).map((row) => known.get(Number(row.elite))!).filter((skill) => !own.some(([one]) => one === skill));
    const ranksIn = (hard: number) => all(ranks).filter((row) => row.hard === hard).map((row): [string, number] => [String(row.attribute), Number(row.rank)]);
    const damage = (resists: number) => all(weak).filter((row) => row.resists === resists).map((row) => String(row.damage_type));
    const usual = Map.groupBy(all(healths), (row) => Number(row.level));
    return {
      slug: give(String(it.name), pageOf(it.source)),
      name: String(it.name),
      profession: text(it.profession),
      secondary: text(all(seconds)[0]?.secondary),
      creature: text(it.creature),
      boss: it.boss === 1,
      fleshy: it.fleshy === null ? null : it.fleshy === 1,
      levels: all(levels).map((row) => [Number(row.normal), number(row.hard)]),
      skills: [...own, ...more.map((skill): [number] => [skill])],
      places: all(stands).map((row) => placeAt(row.location)),
      drops: all(drops).map((row) => pair(String(row.name), text(row.only_if))),
      spots: all(spots).map((row) => [Number(row.map), row.hard === 1 ? 1 : 0, Number(row.level), Number(row.x), Number(row.y)]),
      about: all(bosses).map((row) => {
        const area = areaOf(0, [], row as Row & Placed);
        const { x, y } = inMap(area, onContinent(Number(row.x), Number(row.y)));
        return {
          map: Number(row.map),
          x: Math.round(x),
          y: Math.round(y),
          hardOnly: row.hard_only === 1,
          seldom: row.seldom === 1,
          when: (when.get(Number(row.id)) ?? []).map((one) => `${one.relation} ${one.quest}`),
        };
      }),
      armies: all(armies).map((row) => String(row.army)),
      armor: it.armor === null ? all(armor).map((row) => [String(row.damage_type), Number(row.armor)]) : [["all", Number(it.armor)], ...all(armor).map((row): [string, number] => [String(row.damage_type), Number(row.armor)])],
      armorLevel: number(all(armorLevels)[0]?.level),
      weak: damage(0),
      resists: damage(1),
      ranks: { normal: ranksIn(0), hard: ranksIn(1) },
      health: [...usual].map(([level, [first]]) => [level, Number(first!.value)]),
      note: text(it.note),
      picture: pictures.get(String(it.source)) ?? null,
      source: String(it.source),
    };
  });
  const byLevel = rows(db, "SELECT * FROM level ORDER BY level").map((it) => ({
    level: Number(it.level),
    health: Number(it.health),
    moreInHardMode: Number(it.more_health_in_hard_mode),
    armor: Number(it.armor),
  }));
  return { skills, places, levels: byLevel, foes };
}

/** The parts of the addresses of all quests, by their names. */
function questSlugs(db: Database): Map<string, string> {
  const give = slugs();
  return new Map(rows(db, "SELECT name FROM wiki_quest ORDER BY name").map((it) => [keyOf(it.name), give(String(it.name))]));
}
/** The wiki does not always write the same name with the same capitals. */
const keyOf = (name: SqlValue | undefined) => String(name).toLowerCase();

function readNpcs(db: Database, maps: MapOf[]): Files["npcs"] {
  const pictures = readPictures(db);
  const { places, placeAt } = placesFrom(db, maps);
  const of = (sql: string) => by(rows(db, sql), "npc");
  const kinds = new Map(rows(db, "SELECT * FROM wiki_npc_is").map((it) => [Number(it.wiki_npc), String(it.kind)]));
  const stands = of("SELECT * FROM wiki_npc_location");
  const services = of("SELECT * FROM wiki_npc_service ORDER BY service");
  const wares = of("SELECT * FROM wiki_npc_ware ORDER BY npc, place");
  const costs = of("SELECT * FROM wiki_npc_ware_cost ORDER BY npc, place, item");
  const quests = of("SELECT * FROM wiki_npc_quest ORDER BY gives DESC, quest");
  const pages = questSlugs(db);
  const spots = of("SELECT o.wiki_npc AS npc, n.map, n.x, n.y FROM npc_of_wiki o JOIN npc n ON n.id = o.npc ORDER BY n.map, n.id");
  const give = slugs();
  const known = rows(db, "SELECT * FROM wiki_npc ORDER BY name, id").map((it): NpcOf => {
    const id = Number(it.id);
    const paid = by(costs.get(id) ?? [], "place");
    return {
      slug: give(String(it.name), pageOf(it.source)),
      name: String(it.name),
      kind: kinds.get(id) ?? "others",
      services: (services.get(id) ?? []).map((row) => String(row.service)),
      profession: text(it.profession),
      places: (stands.get(id) ?? []).map((row) => pair(placeAt(row.location), text(row.only_if))),
      spots: (spots.get(id) ?? []).map((row) => [Number(row.map), Number(row.x), Number(row.y)]),
      wares: (wares.get(id) ?? []).map((row) => ({
        kind: row.kind as Ware["kind"],
        name: String(row.name),
        details: text(row.details),
        gold: number(row.gold),
        costs: (paid.get(Number(row.place)) ?? []).map((cost) => [String(cost.item), Number(cost.amount)]),
      })),
      quests: (quests.get(id) ?? []).map((row): NpcOf["quests"][number] => {
        const page = pages.get(keyOf(row.quest));
        return page ? [String(row.quest), row.gives === 1, page] : [String(row.quest), row.gives === 1];
      }),
      picture: pictures.get(String(it.source)) ?? null,
      source: String(it.source),
    };
  });
  // Those that only recordings know. Without a name nobody can look for them
  const others = Map.groupBy(
    rows(db, `SELECT n.*, k.kind FROM npc n JOIN npc_is k ON k.npc = n.id WHERE n.name IS NOT NULL AND n.id NOT IN (SELECT npc FROM npc_of_wiki) ORDER BY n.name, n.map`),
    (it) => String(it.name).toLowerCase(),
  );
  const seen = [...others.values()].map((all): NpcOf => ({
    slug: give(String(all[0]!.name)),
    name: String(all[0]!.name),
    kind: String(all[0]!.kind),
    services: [],
    profession: text(all[0]!.profession),
    places: [],
    spots: all.map((row) => [Number(row.map), Number(row.x), Number(row.y)]),
    wares: [],
    quests: [],
    picture: null,
    source: null,
  }));
  return { places, npcs: [...known, ...seen].sort((a, b) => a.name.localeCompare(b.name)) };
}

const KINDS_OF_QUESTS: Record<string, QuestKind> = { "Primary quest": "main", "Secondary quest": "side", Mission: "mission", "Mini-mission": "mission", "Festival quest": "festival" };

/** Each reward as most pages write it: "gold" is "Gold". */
function rewardNames(all: Row[]): (reward: SqlValue | undefined) => string {
  const names = new Map<string, string>([["xp", "Experience"]]);
  const spelled = Map.groupBy(all.map((it) => said(it.reward)), keyOf);
  for (const [key, same] of spelled) {
    if (names.has(key)) continue;
    const counts = Map.groupBy(same, (it) => it);
    names.set(key, [...counts].sort((a, b) => b[1].length - a[1].length)[0]![0]);
  }
  return (reward) => names.get(keyOf(said(reward)))!;
}
/** "Experience (when repeated)" has in its brackets who gets it. */
function parted(it: Row): Row {
  const [, reward, when] = /^(Experience|.+ points) [([](.+?)\.?[)\]]$/.exec(String(it.reward)) ?? [];
  return reward ? { ...it, reward, only_if: it.only_if ?? when! } : it;
}

function readQuests(db: Database, maps: MapOf[], npcs: NpcOf[]): Files["quests"] {
  const { places, placeAt } = placesFrom(db, maps);
  const pages = questSlugs(db);
  const of = (sql: string) => Map.groupBy(rows(db, sql), (it) => keyOf(it.quest));
  const needs = of("SELECT * FROM wiki_quest_requirement ORDER BY quest, place");
  const steps = of("SELECT * FROM wiki_quest_step ORDER BY quest, place");
  const gives = rows(db, "SELECT * FROM wiki_quest_reward ORDER BY quest, place").filter((it) => it.reward !== "None").map(parted);
  const nameOf = rewardNames(gives);
  const rewards = Map.groupBy(gives, (it) => keyOf(it.quest));
  const classes = of("SELECT * FROM wiki_quest_class ORDER BY quest, profession");
  const story = of("SELECT * FROM wiki_main_quest");
  // A page about the discussion of a page is no quest
  const links = rows(db, "SELECT quest, next FROM wiki_quest_next ORDER BY quest, next").filter((it) => !/^Talk:/.test(`${it.quest}`) && !/^Talk:/.test(`${it.next}`));
  const [after, before] = [Map.groupBy(links, (it) => keyOf(it.quest)), Map.groupBy(links, (it) => keyOf(it.next))];
  const people = new Map<string, [string, boolean][]>();
  for (const { slug, quests } of npcs) {
    for (const [, isGiven, quest] of quests) if (quest) people.set(quest, [...(people.get(quest) ?? []), [slug, isGiven]]);
  }
  const locations = new Map(rows(db, "SELECT l.id, l.name FROM location l JOIN area a ON a.location = l.id").map((it) => [keyOf(it.name), it.id]));
  const missions = new Map(maps.filter((it) => it.what === "mission").map((it) => [keyOf(it.name.replace(/ \(outpost\)$/, "")), it.id]));
  /** Where a mission is. Some have the name of an area, which is another map. */
  const placeOf = (name: string): number | null => {
    const key = keyOf(name.replace(/ \(mission.*\)$/, ""));
    const location = locations.get(key);
    if (location === undefined) return null;
    const { region, campaign } = places[placeAt(location)]!;
    return places.push({ name: name.replace(/ \(mission.*\)$/, ""), map: missions.get(key) ?? null, region, campaign }) - 1;
  };
  const quests = rows(db, "SELECT * FROM wiki_quest ORDER BY name").map((it): QuestOf => {
    const name = String(it.name);
    const key = keyOf(name);
    const all = (table: Map<string, Row[]>) => table.get(key) ?? [];
    const [part] = all(story);
    const slug = pages.get(key)!;
    const kind = KINDS_OF_QUESTS[String(it.kind)] ?? "side";
    return {
      slug,
      name,
      kind,
      campaign: text(it.campaign) ?? text(part?.campaign),
      story: part ? { campaign: String(part.campaign), chapter: String(part.chapter), place: Number(part.place) } : null,
      classes: all(classes).map((row) => String(row.profession)),
      isRepeatable: it.is_repeatable === 1,
      isAlone: it.is_alone === 1,
      isMaster: it.is_master === 1,
      needs: all(needs).map((row) => ({ kind: String(row.kind), text: said(row.needs) })),
      before: all(before).map((row) => String(row.quest)),
      after: all(after).map((row) => String(row.next)),
      steps: all(steps).map((row) => stepSaid(row.step)),
      rewards: all(rewards).map((row): QuestOf["rewards"][number] => (row.only_if === null ? [nameOf(row.reward), Number(row.amount)] : [nameOf(row.reward), Number(row.amount), String(row.only_if)])),
      npcs: (people.get(slug) ?? []).sort((a, b) => Number(b[1]) - Number(a[1])),
      place: kind === "mission" ? placeOf(name) : null,
      source: String(it.source),
    };
  });
  return { places, quests };
}

function readItems(db: Database, npcs: NpcOf[]): ItemOf[] {
  const taken = new Map<string, Map<string, number>>();
  for (const { slug, wares } of npcs) {
    for (const { kind, costs } of wares) {
      if (kind !== "collector") continue;
      for (const [item] of costs) {
        const all = taken.get(item.toLowerCase()) ?? new Map<string, number>();
        taken.set(item.toLowerCase(), all.set(slug, (all.get(slug) ?? 0) + 1));
      }
    }
  }
  const give = slugs();
  return rows(db, "SELECT i.*, (SELECT count(*) FROM wiki_drop d WHERE d.item = i.id) AS foes FROM wiki_item i ORDER BY i.name").map((it) => ({
    slug: give(String(it.name)),
    name: String(it.name),
    kind: text(it.kind) as ItemOf["kind"],
    foes: Number(it.foes),
    taken: [...(taken.get(String(it.name).toLowerCase()) ?? [])],
    source: String(it.source),
  }));
}

function readPets(db: Database, maps: MapOf[]): Files["pets"] {
  const pictures = readPictures(db);
  const { places, placeAt } = placesFrom(db, maps);
  const stands = by(rows(db, "SELECT w.animal, w.level, a.location FROM area_animal w JOIN area a ON a.id = w.area ORDER BY w.level, a.location"), "animal");
  const spots = Map.groupBy(rows(db, "SELECT * FROM animal_on_map WHERE tameable IS NOT NULL ORDER BY map, id"), (it) => String(it.tameable));
  const give = slugs();
  const pets = rows(db, "SELECT a.*, s.name AS fourth FROM animal a LEFT JOIN skill s ON s.id = a.each_fourth_attack ORDER BY a.name").map((it): PetOf => ({
    slug: give(String(it.name)),
    name: String(it.name),
    family: text(it.family) ?? "other",
    damage: String(it.damage_type),
    damageIfDire: text(it.damage_type_if_dire),
    attackTime: Number(it.attack_time),
    fasterMove: Number(it.faster_move),
    fourthAttack: text(it.fourth),
    places: (stands.get(Number(it.id)) ?? []).map((row) => [placeAt(row.location), Number(row.level)]),
    spots: (spots.get(String(it.name)) ?? []).map((row) => [Number(row.map), Number(row.level), Number(row.x), Number(row.y)]),
    picture: pictures.get(String(it.source)) ?? null,
    source: String(it.source),
  }));
  const evolutions = rows(db, "SELECT * FROM evolution ORDER BY name").map((it) => ({
    name: String(it.name),
    health: Number(it.health),
    damage: [Number(it.least_damage), Number(it.most_damage)] as [number, number],
  }));
  return { places, evolutions, pets };
}

/** Foes that can be left in a run that still counts as a whole one: some walk away or come later. */
const MOST_LEFT = 0.02;

function readRuns(db: Database): Files["runs"] {
  const drops = Map.groupBy(rows(db, "SELECT recording, rarity, count FROM seen_run_drop"), (it) => it.recording);
  const isWhole = (it: Row) => Number(it.still_left) <= Number(it.killed) * MOST_LEFT;
  const all = rows(db, "SELECT * FROM seen_run WHERE dead_before = 0 ORDER BY map, seconds, killed");
  const read = (runs: typeof all) =>
    runs.map((it) => ({
      map: Number(it.map),
      party: Number(it.party),
      seconds: Number(it.seconds),
      killed: Number(it.killed),
      coins: Number(it.coins),
      items: Object.fromEntries((drops.get(it.recording!) ?? []).map(({ rarity, count }) => [rarity, Number(count)])),
    }));
  return { runs: read(all.filter(isWhole)), parts: read(all.filter((it) => !isWhole(it))) };
}

/** Opens both databases for as long as `use` takes. `home` is the folder of the repository. */
export async function withWorld<T>(home: string, use: (db: Database, world: World) => T | Promise<T>): Promise<T> {
  const sql = await initSqlJs({ locateFile: () => createRequire(import.meta.url).resolve("sql.js/dist/sql-wasm.wasm") });
  const files = await Promise.all(["world/world.db", "world/ground.db"].map((it) => readFile(join(home, it))));
  const [db, ground] = files.map((it) => new sql.Database(it)) as [Database, Database];
  try {
    return await use(db, World.of(db, ground));
  } finally {
    db.close();
    ground.close();
  }
}

/** Everything that the pages of the database show. */
export const readDatabase = (home: string): Promise<Files> => withWorld(home, async (db, world) => filesFrom(db, world, await skillNames(home)));

const skillNames = async (home: string) => namesOfSkills(await readFile(join(home, SKILL_INFO), "utf8"));

function filesFrom(db: Database, world: World, names: Map<number, string>): Files {
  const maps = readMaps(db, world);
  const npcs = readNpcs(db, maps);
  const all = { maps: { maps }, foes: readFoes(db, maps), items: { items: readItems(db, npcs.npcs) }, npcs, pets: readPets(db, maps), quests: readQuests(db, maps, npcs.npcs), runs: readRuns(db), story: readStory(db) };
  const start = startOf(all, readSkills(db, names));
  const sources = sourcesFrom(all, new Set(rows(db, "SELECT name FROM skill WHERE list != 'monster'").map((it) => slugOf(String(it.name)))), pricesOf(db));
  return { ...all, sources, names: namesOf(all), start };
}

/** What a rune trader wanted for runes and insignias when somebody recorded it. The game writes them as `digits` among the upgrades of an item, as in
 *  the view `ware_exactly`. */
const pricesOf = (db: Database): Record<string, number> =>
  Object.fromEntries(
    rows(
      db,
      `SELECT u.mod, min(w.least_price) AS price FROM npc_ware w JOIN upgrade u ON u.kind IN ('runes', 'insignias') AND instr(w.mods, u.digits) > 0
       WHERE w.kind = 8 AND w.least_price IS NOT NULL GROUP BY u.mod ORDER BY u.mod`,
    ).map((it) => [String(it.mod), Number(it.price)]),
  );

/** The map on the start page. */
const EXAMPLE = "wajjun-bazaar";

function startOf({ maps: { maps }, foes, items, npcs, pets, quests, runs }: Omit<Files, "sources" | "names" | "start">, skills: Skill[]): Files["start"] {
  const { id, slug, name } = maps.find((it) => it.slug === EXAMPLE) ?? maps[0]!;
  const byId = new Map(maps.map((it) => [it.id, it]));
  return {
    counts: { maps: maps.length, foes: foes.foes.length, items: items.items.length, pets: pets.pets.length, npcs: npcs.npcs.length, quests: quests.quests.length },
    map: { id, slug, name, foes: foes.foes.flatMap((foe) => foe.spots.filter(([map, hard]) => map === id && hard === 1).map(([, , , x, y]): [number, number] => [x, y])) },
    farms: ranked(mapRows(farmsOf(runs.runs, byId), byId, null), "gold").slice(0, 5).map((it): [string, number] => [byId.get(it.maps[0]!)!.name, Math.round((it.gold ?? 0) * 10) / 10]),
    skills: skills.map(({ id, name, profession, elite }) => [id, name, profession, elite ? 1 : 0]),
  };
}

const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

/** What the search goes by. */
function namesOf({ maps, foes, items, npcs, pets, quests }: Omit<Files, "sources" | "names" | "start">): Found[] {
  const elites = foes.skills.filter((it) => it.elite && it.isForPlayers);
  return [
    ...maps.maps.map((it): Found => ["map", it.slug, it.name, [capital(it.what ?? "map"), it.region].filter(Boolean).join(", ")]),
    ...foes.foes.map((it): Found => ["foe", it.slug, it.name, [it.boss ? "Boss" : "Foe", it.profession, it.creature?.toLowerCase()].filter(Boolean).join(", ")]),
    ...elites.map((it): Found => ["elite", slugOf(it.name), it.name, ["Elite skill", it.profession].filter(Boolean).join(", ")]),
    ...items.items.map((it): Found => ["item", it.slug, it.name, it.kind ? capital(it.kind === "unique" ? "unique item" : it.kind) : "Item"]),
    ...pets.pets.map((it): Found => ["pet", it.slug, it.name, `Pet, ${it.family}`]),
    ...npcs.npcs.map((it): Found => ["npc", it.slug, it.name, capital(it.services[0] ?? "NPC")]),
    ...quests.quests.map((it): Found => ["quest", it.slug, it.name, [QUEST_NAMES[it.kind].one, it.campaign].filter(Boolean).join(", ")]),
  ];
}

/** The groups of foes on each map in hard mode. */
function groupsOf(db: Database): Map<number, Group[]> {
  const all = rows(
    db,
    `SELECT g.map, g.number, g.x, g.y, f.name, 1.0 * sum(k.count) / g.seen AS count, max(EXISTS (SELECT 1 FROM boss b JOIN foe o ON o.id = b.foe WHERE o.name = f.name)) AS boss
     FROM spawn_group g JOIN spawn_kind k ON k.spawn_group = g.id JOIN seen_foe f ON f.model = k.seen_foe
     WHERE g.hard = 1 AND f.name IS NOT NULL GROUP BY g.id, f.name ORDER BY g.map, g.number`,
  );
  const maps = by(all, "map");
  return new Map(
    [...maps].map(([map, own]) => [
      map,
      [...by(own, "number")].map(([number, foes]) => ({
        number,
        x: Number(foes[0]!.x),
        y: Number(foes[0]!.y),
        foes: foes.map((it) => ({ name: String(it.name), count: Number(it.count), boss: it.boss === 1 })),
      })),
    ]),
  );
}
export const readGroups = (home: string) => withWorld(home, async (db) => groupsOf(db));

/** So many cells the longer side of a map has in a picture of a whole continent. */
const COARSE = 90;

interface All {
  files: Files;
  outlines: Map<number | OutpostGround, Outline>;
  /** On the continent there is the outpost of a mission, and not the ground that the mission is played on. */
  coarse: Map<number, Outline>;
  /** Only of maps on which one can plan a way, from an outpost or from another map. */
  floors: Map<number, Floor>;
  groups: Map<number, Group[]>;
}

/** The same, and the ground of all maps by their numbers, without what cannot be reached. It takes about half a minute. */
export const readAll = (home: string): Promise<All> =>
  withWorld(home, async (db, world) => {
    const files = filesFrom(db, world, await skillNames(home));
    // Somebody can come there from another map, and go on with a way
    const isBehind = (map: number) => !OUTPOSTS.has(map) && WAYS.has(map);
    const [outlines, coarse, floors] = [new Map<number | OutpostGround, Outline>(), new Map<number, Outline>(), new Map<number, Floor>()];
    const insideOf = ({ pieces, beyond }: Pick<GameMap, "pieces" | "beyond">) => [...pieces].filter(([place]) => !beyond.has(place)).map(([, piece]) => piece);
    for (const { id, hasGround, from } of files.maps.maps) {
      const outpost = await world.outpostOf(id);
      const settled = outpost && insideOf(outpost);
      const own = settled && outlineOf(settled);
      if (own) outlines.set(outpostGround(id), own);
      if (!hasGround) continue;
      const map = await world.load(id);
      const inside = insideOf(map);
      const [outline, small] = [outlineOf(inside), outlineOf(settled ?? inside, COARSE)];
      const walked = outlineOf(walkedOn(map, WALKED.get(id) ?? []))?.path;
      if (outline) outlines.set(id, walked ? { ...outline, walked } : outline);
      if (small) coarse.set(id, small);
      if (from || isBehind(id)) floors.set(id, floorOf(inside));
    }
    return { files, outlines, coarse, floors, groups: groupsOf(db) };
  });
