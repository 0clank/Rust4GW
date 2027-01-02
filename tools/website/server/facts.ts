// Reads everything that the page needs from world/world.db and from the tables of gw-data, once when the page is started.

import { execFile } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { promisify } from "node:util";
import initSqlJs, { type Database } from "sql.js";
import type { Effect, Facts, Farm, FarmMember, Given, Grows, Hero, OfMode, Side, Skill, UpgradeKind, Where } from "../src/build-editor/facts";
import { run } from "../src/build-editor/program.ts";
import type { Mode } from "../src/build-editor/team";
import { programForBrowser, readTexts } from "./browser.ts";
import { noteOf } from "./route-notes.ts";
import { programIn } from "./simulate.ts";

type Row = Record<string, string | number | null>;

/** Numbers of the game: gw-core, `Profession`. */
const PROFESSIONS = [
  "warrior",
  "ranger",
  "monk",
  "necromancer",
  "mesmer",
  "elementalist",
  "assassin",
  "ritualist",
  "paragon",
  "dervish",
];

/** Skills that a character can put on its bar. The other lists have those of foes, of disguises and of missions. */
const ON_A_BAR = `(
  (list NOT IN ('common', 'monster') AND (kind IS NULL OR kind IN ('duplicate skill', 'resurrection skill')))
  OR (list = 'common' AND pve_only = 1 AND (kind IS NULL OR kind = 'resurrection skill'))
  OR name = 'Resurrection Signet'
) AND name NOT LIKE '%(PvP)'`;

/** The game has these twice, and the wiki once: https://wiki.guildwars.com/wiki/Allegiance_rank. Those of the Luxons have the lower
 * numbers, as TRIPLE_SHOT_LUXON and TRIPLE_SHOT_KURZICK in gw-data: generated/skills.rs. */
const LUXON = [1948, 1949, 1950, 1951, 1952, 1953, 1954, 1955, 1957, 2051];

function rows(db: Database, sql: string): Row[] {
  const [answer] = db.exec(sql);
  if (!answer) return [];
  return answer.values.map((values) => Object.fromEntries(answer.columns.map((name, at) => [name, values[at] as string])));
}

const text = (value: string | number | null | undefined) => (value === null || value === undefined ? "" : String(value));
const number = (value: string | number | null | undefined) => (value === null || value === undefined ? null : Number(value));

/** `(1, "Healing Signet", 1, false),` */
export function namesOfSkills(source: string): Map<number, string> {
  const names = new Map<number, string>();
  for (const [, id, name] of source.matchAll(/^\s*\((\d+), ("(?:[^"\\]|\\.)*"), \d+, (?:true|false)\),$/gm)) {
    names.set(Number(id), JSON.parse(name!) as string);
  }
  return names;
}

/** `Hero { id: HeroId(1), name: "NORGU", display_name: "Norgu", profession: Some(Profession::Mesmer) },` */
export function readHeroes(source: string): Hero[] {
  const line = /HeroId\((\d+)\).*display_name: "([^"]+)", profession: (?:None|Some\(Profession::(\w+)\))/g;
  return [...source.matchAll(line)].map(([, id, name, profession]) => ({
    id: Number(id),
    name: name!,
    profession: profession?.toLowerCase() ?? null,
  }));
}

/** The names of all summoning stones that the simulation knows, from its table. */
export function readStones(source: string): string[] {
  const table = source.split("const STONES")[1]?.split("\n];")[0] ?? "";
  return [...table.matchAll(/"([A-Z_]+)",\s*\d+,/g)].map(([, name]) => name!);
}

/** In plain words, for as long as the description of the wiki is not there. */
function wordsOf(effect: Row): string {
  const words = text(effect.what).replaceAll("_", " ");
  const numbers = text(effect.numbers).split(",");
  const has = (name: string) => numbers.includes(name);
  const all = [
    effect.what === "other" ? "" : `${effect.less ? "less " : ""}${words}`,
    effect.of && `(${text(effect.of)})`,
    has("amount") && "{amount}",
    effect.damage_type && `${text(effect.damage_type)} damage`,
    effect.ignores_armor && "that ignores armor",
    effect.text && text(effect.text),
    has("targets") && "{targets} targets",
    has("times") && "{times} times",
    has("lasts") && "for {lasts} s",
    has("chance") && "with a chance of {chance}%",
    effect.target && `for ${text(effect.target)}`,
    effect.area && text(effect.area),
    effect.starts_on && `on ${text(effect.starts_on)}`,
    effect.only_if && `if ${text(effect.only_if)}`,
  ];
  return all.filter(Boolean).join(" ");
}

function readEffects(db: Database): Map<number, Effect[]> {
  const scales = new Map<number, { attribute: string | null; values: number[] }>();
  for (const row of rows(db, "SELECT id, attribute FROM skill_scale")) {
    scales.set(Number(row.id), { attribute: row.attribute as string | null, values: [] });
  }
  for (const row of rows(db, "SELECT scale, rank, value FROM skill_scale_value ORDER BY rank")) {
    const values = scales.get(Number(row.scale))?.values;
    if (values) values[Number(row.rank)] = Number(row.value);
  }
  const numbers = new Map<number, Row[]>();
  for (const row of rows(db, "SELECT effect, name, value, scale FROM skill_effect_number")) {
    const effect = Number(row.effect);
    numbers.set(effect, [...(numbers.get(effect) ?? []), row]);
  }
  const effects = new Map<number, Effect[]>();
  for (const row of rows(db, "SELECT * FROM skill_effect ORDER BY skill, place")) {
    const own = numbers.get(Number(row.id)) ?? [];
    let attribute: string | null = null;
    const read = own.map((it): [string, Grows] => {
      const scale = it.scale === null ? undefined : scales.get(Number(it.scale));
      attribute ??= scale?.attribute ?? null;
      return [text(it.name), scale ? scale.values : Number(it.value)];
    });
    const effect: Effect = {
      text: wordsOf({ ...row, numbers: own.map((it) => it.name).join(",") }),
      numbers: Object.fromEntries(read),
      ...(attribute ? { attribute } : {}),
    };
    const skill = Number(row.skill);
    effects.set(skill, [...(effects.get(skill) ?? []), effect]);
  }
  return effects;
}

/** The same skills as in crates/gw-simulate/src/pets.rs: needs_pet. */
const NEEDS_PET = `SELECT id FROM skill
  WHERE type LIKE '%pet attack%' OR name IN ('Charm Animal', 'Charm Drake') OR id IN (SELECT skill FROM skill_effect WHERE target = 'pet')`;

/** Those that a player or a hero can have, by the numbers of the game. */
export function readSkills(db: Database, names: Map<number, string>): Skill[] {
  const forPets = new Set(rows(db, NEEDS_PET).map((row) => Number(row.id)));
  const ids = new Map<number, number[]>();
  for (const row of rows(db, "SELECT game_skill, skill FROM skill_game_id ORDER BY sure DESC, game_skill")) {
    const skill = Number(row.skill);
    ids.set(skill, [...(ids.get(skill) ?? []), Number(row.game_skill)]);
  }
  const byName = new Map([...names].reverse().map(([id, name]) => [name.toLowerCase(), id]));
  const effects = readEffects(db);
  const skills: Skill[] = [];
  for (const row of rows(db, `SELECT * FROM skill WHERE ${ON_A_BAR} ORDER BY name`)) {
    const name = text(row.name);
    const known = ids.get(Number(row.id)) ?? [];
    const named = known.filter((id) => names.get(id)?.toLowerCase() === name.toLowerCase());
    const first = named[0] ?? known[0] ?? byName.get(name.toLowerCase());
    if (first === undefined) continue;
    const ofAllegiance = LUXON.includes(first) ? named.slice(0, 2) : [];
    const skill = (id: number, name: string): Skill => ({
      id,
      name,
      profession: row.profession as string | null,
      attribute: row.attribute as string | null,
      type: text(row.type),
      elite: Boolean(row.elite),
      pveOnly: Boolean(row.pve_only),
      energy: number(row.energy),
      adrenaline: number(row.adrenaline),
      sacrifice: number(row.sacrifice),
      upkeep: number(row.upkeep),
      overcast: number(row.overcast),
      activation: number(row.activation),
      recharge: number(row.recharge),
      effects: effects.get(Number(row.id)) ?? [],
      ...(forPets.has(Number(row.id)) ? { needsPet: true } : {}),
    });
    if (ofAllegiance.length === 2) {
      const [luxon, kurzick] = ofAllegiance as [number, number];
      skills.push(skill(kurzick, `${name} (Kurzick)`), skill(luxon, `${name} (Luxon)`));
    } else {
      skills.push(skill(first, name));
    }
  }
  return skills;
}

/** Wands can have "of the Necromancer" and the like as well, which the database does not know. The announcement calls them rods:
 * https://wiki.guildwars.com/wiki/Feedback:Game_updates/20250415 */
const OF_PROFESSION = /^MOD_OF_THE_/;

function readUpgrades(db: Database): Facts["upgrades"] {
  const groups = <T>(sql: string, read: (row: Row) => T) => {
    const all = new Map<number, T[]>();
    for (const row of rows(db, sql)) {
      const key = Number(row.key);
      all.set(key, [...(all.get(key) ?? []), read(row)]);
    }
    return all;
  };
  const of = groups("SELECT effect AS key, of FROM upgrade_effect_of ORDER BY place", (row) => text(row.of));
  const pieces = groups("SELECT effect AS key, body_part, amount FROM upgrade_effect_piece", (row) => row);
  const fits = groups("SELECT upgrade AS key, weapon_kind FROM upgrade_fits ORDER BY place", (row) => text(row.weapon_kind));
  const gives = groups("SELECT upgrade AS key, * FROM upgrade_effect ORDER BY upgrade, place", (row): Given => {
    const own = pieces.get(Number(row.id));
    return {
      what: text(row.what),
      amount: number(row.amount),
      ...(row.against ? { against: text(row.against) } : {}),
      ...(row.only_if ? { onlyIf: text(row.only_if) } : {}),
      ...(row.chance ? { chance: Number(row.chance) } : {}),
      ...(row.once ? { once: true } : {}),
      ...(row.text ? { text: text(row.text) } : {}),
      ...(of.has(Number(row.id)) ? { of: of.get(Number(row.id))! } : {}),
      ...(own ? { pieces: Object.fromEntries(own.map((it) => [text(it.body_part), Number(it.amount)])) } : {}),
    };
  });
  return rows(db, "SELECT * FROM upgrade ORDER BY name, id").map((row) => ({
    mod: text(row.mod),
    digits: text(row.digits),
    kind: row.kind as UpgradeKind,
    name: text(row.name),
    profession: row.profession as string | null,
    fits: [...(fits.get(Number(row.id)) ?? []), ...(OF_PROFESSION.test(text(row.mod)) ? ["wand"] : [])],
    gives: gives.get(Number(row.id)) ?? [],
  }));
}

function readProfessions(db: Database, attributeIds: Map<string, number>): Facts["professions"] {
  const attributes = rows(db, "SELECT * FROM attribute WHERE profession IS NOT NULL ORDER BY is_primary DESC, name");
  const against = rows(db, "SELECT * FROM armor_against");
  const pieces = rows(
    db,
    "SELECT profession, sum(health) health, sum(energy) energy, sum(energy_regeneration) arrows FROM armor_piece GROUP BY profession",
  );
  const armor = new Map(rows(db, "SELECT name, armor FROM profession").map((row) => [row.name, Number(row.armor)]));
  return PROFESSIONS.map((name, at) => {
    const own = pieces.find((row) => row.profession === name);
    return {
      id: at + 1,
      name,
      armor: armor.get(name) ?? 60,
      armorAgainst: against
        .filter((row) => row.profession === name)
        .map((row) => ({ kind: text(row.kind), armor: Number(row.armor) })),
      health: Number(own?.health ?? 0),
      energy: Number(own?.energy ?? 0),
      energyArrows: Number(own?.arrows ?? 0),
      attributes: attributes
        .filter((row) => row.profession === name)
        .map((row) => ({
          id: attributeIds.get(text(row.name)) ?? -1,
          name: text(row.name),
          isPrimary: Boolean(row.is_primary),
        })),
    };
  });
}

function readConsumables(db: Database): Facts["consumables"] {
  const gives = rows(db, "SELECT * FROM consumable_effect");
  return rows(db, "SELECT * FROM consumable ORDER BY whole_party DESC, item").map((row) => ({
    effect: Number(row.game_skill),
    item: text(row.item),
    minutes: Number(row.minutes),
    wholeParty: Boolean(row.whole_party),
    gives: gives
      .filter((it) => it.game_skill === row.game_skill)
      .map((it) => ({ what: text(it.what), amount: Number(it.amount), of: (it.of as string | null) ?? null })),
  }));
}

function readAnimals(db: Database): Facts["animals"] {
  const sql = "SELECT a.*, s.name AS own_skill FROM animal a LEFT JOIN skill s ON s.id = a.each_fourth_attack ORDER BY a.name";
  return rows(db, sql).map((row) => ({
    name: text(row.name),
    damageType: text(row.damage_type),
    damageTypeIfDire: row.damage_type_if_dire as string | null,
    attackTime: Number(row.attack_time),
    fasterMove: Number(row.faster_move),
    eachFourthAttack: row.own_skill as string | null,
  }));
}

function readEvolutions(db: Database): Facts["evolutions"] {
  return rows(db, "SELECT * FROM evolution ORDER BY health DESC").map((row) => ({
    name: text(row.name),
    health: Number(row.health),
    damage: [Number(row.least_damage), Number(row.most_damage)],
  }));
}

/** Lets the program for the browsers say what `mcp playable` says. */
export async function askProgramForBrowser(home: string): Promise<string> {
  const program = await WebAssembly.compile(await readFile(programForBrowser(home)));
  const texts = Object.entries(await readTexts(home)).map(([path, text]) => [path, Buffer.from(text)]);
  const databases = ["world/world.db", "world/ground.db"].map(async (path) => [path, await readFile(join(home, path))]);
  const files = Object.fromEntries([...texts, ...(await Promise.all(databases))]);
  const lines: string[] = [];
  const error = await run({ program, files }, ["playable"], (line) => lines.push(line));
  if (error !== null) throw new Error(error);
  return lines.join("\n");
}

async function askProgram(home: string): Promise<string> {
  const { stdout } = await promisify(execFile)(programIn(home), ["playable"], { cwd: home, windowsHide: true, maxBuffer: 16_000_000 });
  return stdout;
}

/** What `mcp playable` tells about a map: crates/gw-simulate/src/playable.rs. */
interface Playable {
  id: number;
  name: string;
  is_mission: boolean;
  party: number | null;
  rewards: Record<Mode, { master_below: number; expert_below: number } | { master_alive: number; expert_alive: number } | null>;
  normal: { foes: { name: string; count: number }[]; seen_in_other_mode: boolean };
  hard: Playable["normal"];
  only_part: string | null;
  /** Nothing in older programs. */
  farm?: { file: string; about: string | null; map: string | null } | null;
}

/** What is read of the file of a bot: docs/bot-format.md. */
interface Bot {
  mode?: string;
  player: { profession: string; build: string; equipment?: FarmMember["gear"] }[];
  party: { heroes: { hero: string; profession: string; build: string }[] };
}

/** The party that the bot of a farm asks for. */
async function readFarm(home: string, { file, about, map }: NonNullable<Playable["farm"]>): Promise<Farm> {
  const { mode, player, party } = JSON.parse(await readFile(join(home, file), "utf8")) as Bot;
  // There can be builds for several professions
  const [you] = player;
  if (!you) throw new Error(`${file} has no build for the player`);
  const heroes = party.heroes.map(({ hero, profession, build }): FarmMember => ({ hero, profession, build, gear: null }));
  return {
    map: map ?? "",
    about: about && noteOf(file.replace(/^bots\/|\.json$/g, ""), about),
    mode: mode === "hard" ? "hard" : "normal",
    party: [{ hero: null, profession: you.profession, build: you.build, gear: you.equipment ?? null }, ...heroes],
  };
}

/** The maps and missions that the simulation can play, or `null` if it is not built or older than this question. */
async function askForMaps(home: string, plays: Where): Promise<Facts["maps"] | null> {
  try {
    return await readPlayable(home, await (plays === "browser" ? askProgramForBrowser(home) : askProgram(home)));
  } catch (error) {
    console.error("The simulation does not say which maps it can play, so the missions are missing.", error);
    return null;
  }
}

export async function readPlayable(home: string, lines: string): Promise<Facts["maps"]> {
  const all = lines.split("\n").filter((it) => it.trim() !== "").map((it) => JSON.parse(it) as Playable);
  const read = all.map(async (it) => {
    const ofMode = (mode: Mode): OfMode => {
      const rewards = it.rewards[mode];
      const ofMission =
        rewards &&
        ("master_below" in rewards
          ? { masterBelow: rewards.master_below, expertBelow: rewards.expert_below }
          : { masterAlive: rewards.master_alive, expertAlive: rewards.expert_alive });
      return {
        foes: it[mode].foes,
        isSeenInOther: it[mode].seen_in_other_mode,
        rewards: ofMission,
      };
    };
    const modes = { normal: ofMode("normal"), hard: ofMode("hard") };
    const farm = it.farm ? await readFarm(home, it.farm) : null;
    return { id: it.id, name: it.name, isMission: it.is_mission, party: it.party, modes, farm, onlyPart: it.only_part };
  });
  return Promise.all(read);
}

/** Without the simulation the page can still show maps. Which of them it can play, only the simulation knows. */
function readMaps(db: Database): Facts["maps"] {
  const found = new Map<number, Facts["maps"][number]>();
  const sql = `SELECT g.map, l.name, coalesce(f.name, 'Unknown foe') AS foe, count(*) AS count
    FROM spawn s JOIN spawn_group g ON g.id = s.spawn_group JOIN map m ON m.id = g.map JOIN location l ON l.id = m.location
    LEFT JOIN seen_foe f ON f.model = s.seen_foe
    WHERE g.hard = 1 GROUP BY g.map, foe ORDER BY l.name, count DESC`;
  for (const row of rows(db, sql)) {
    const id = Number(row.map);
    const foe = { name: text(row.foe), count: Number(row.count) };
    const known = found.get(id);
    if (known) {
      known.modes.hard.foes.push(foe);
      continue;
    }
    // Both modes have the same ones
    const foes = [foe];
    const modes = {
      normal: { foes, isSeenInOther: true, rewards: null },
      hard: { foes, isSeenInOther: false, rewards: null },
    };
    found.set(id, { id, name: text(row.name), isMission: false, party: null, modes, farm: null, onlyPart: null });
  }
  return [...found.values()];
}

/** Heroes and the player have it, and nobody can be higher. */
const LEVEL = 20;

function readBasics(db: Database): Facts["basics"] {
  const level = rows(db, `SELECT * FROM character_level WHERE level = ${LEVEL}`)[0] ?? {};
  const rules = new Map(rows(db, "SELECT name, value FROM rule").map((row) => [row.name, Number(row.value)]));
  const costs = [0];
  for (const row of rows(db, "SELECT points FROM attribute_cost ORDER BY rank")) costs.push(costs.at(-1)! + Number(row.points));
  const blessings = rows(db, "SELECT side, min(game_skill) effect, health, health_regeneration FROM blessing GROUP BY side");
  return {
    health: Number(level.health),
    energy: Number(level.energy),
    energyArrows: Number(level.energy_regeneration),
    energyOfStorage: rules.get("energy_of_energy_storage") ?? 0,
    highestRank: rules.get("highest_rank") ?? 0,
    attributePoints: Number(level.attribute_points_with_quests),
    costs,
    titles: rows(db, "SELECT * FROM title_rank ORDER BY title").map((row) => ({
      name: text(row.title),
      highest: Number(row.highest),
    })),
    blessings: blessings.map((row) => ({
      side: row.side as Side,
      effect: Number(row.effect),
      health: Number(row.health),
      healthRegeneration: Number(row.health_regeneration),
    })),
  };
}

function readWeapons(db: Database): Facts["weapons"] {
  const attributes = rows(
    db,
    "SELECT weapon, name, is_anniversary FROM weapon_attribute JOIN attribute ON name = attribute " +
      "ORDER BY is_anniversary, profession, is_primary DESC, name",
  );
  const dividedBy = Number(rows(db, "SELECT value FROM rule WHERE name = 'damage_without_the_ranks_divided_by'")[0]?.value ?? 1);
  return rows(db, "SELECT * FROM weapon ORDER BY name").map((row) => ({
    name: text(row.name),
    kind: text(row.kind),
    attributes: attributes
      .filter((it) => it.weapon === row.name)
      .map((it) => ({ name: text(it.name), isAnniversary: Boolean(it.is_anniversary) })),
    damage: row.least_damage === null ? null : [Number(row.least_damage), Number(row.most_damage)],
    attackTime: number(row.attack_time),
    hands: Number(row.hands),
    armor: number(row.armor),
    energy: number(row.energy),
    withoutRank: {
      damage: row.least_damage === null ? null : [Number(row.least_damage) / dividedBy, Number(row.most_damage) / dividedBy],
      armor: number(row.armor_without_the_ranks),
      energy: number(row.energy_without_the_ranks),
    },
    fasterRecharge: number(row.faster_recharge_chance),
  }));
}

/** Where the names of the game are: `namesOfSkills`. */
export const SKILL_INFO = "crates/gw-data/src/generated/skill_info.rs";

/** `home` is the folder of the repository. */
export async function readFacts(home: string, plays: Where): Promise<Facts> {
  const source = (name: string) => readFile(join(home, name), "utf8");
  const sql = await initSqlJs({ locateFile: () => createRequire(import.meta.url).resolve("sql.js/dist/sql-wasm.wasm") });
  const [data, skillInfo, heroes, attributes, summons, maps] = await Promise.all([
    readFile(join(home, "world/world.db")),
    source(SKILL_INFO),
    source("crates/gw-data/src/generated/heroes.rs"),
    source("crates/gw-data/src/generated/attributes.rs"),
    source("crates/gw-simulate/src/summons.rs"),
    askForMaps(home, plays),
  ]);
  const db = new sql.Database(data);
  try {
    const names = namesOfSkills(skillInfo);
    const ids = [...attributes.matchAll(/\(AttributeId\((\d+)\), "([^"]+)"\)/g)];
    return {
      plays,
      basics: readBasics(db),
      professions: readProfessions(db, new Map(ids.map(([, id, name]) => [name!, Number(id)]))),
      skills: readSkills(db, names),
      skillNames: Object.fromEntries(names),
      upgrades: readUpgrades(db),
      weapons: readWeapons(db),
      consumables: readConsumables(db),
      heroes: readHeroes(heroes),
      stones: readStones(summons),
      animals: readAnimals(db),
      evolutions: readEvolutions(db),
      maps: maps ?? readMaps(db),
    };
  } finally {
    db.close();
  }
}
