// A way over a map that somebody has drawn, with what to do on it. It can go on through an exit to the next map. It is the same as a bot that
// leaves its outpost, step by step: what is drawn becomes one, and one that does nothing else can be opened here. docs/bot-format.md says
// what each action does.

import type { Farm } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import { templateOf } from "../build-editor/rules";
import { readTeam, SLOTS, type Mode, type Team } from "../build-editor/team";
import { isFarmed, type Farmed } from "../community/farmed";
import { OUTPOSTS } from "../map-viewer/outposts";
import { WAYS } from "../map-viewer/ways";
import type { Entrance } from "../site/data";

export type Point = [x: number, y: number];

/** The names of gw-core, range.rs, and how far each one reaches. */
export const RANGES = { adjacent: 166, nearby: 252, area: 322, earshot: 1012, spellcast: 1248, longbow: 1498, spirit: 2512, compass: 5020 } as const;
/** One of the names above, or a distance. */
export type Range = keyof typeof RANGES | number;
export const reachOf = (range: Range) => (typeof range === "number" ? range : RANGES[range]);

/** Each one is one action of the bot. */
export type Part =
  /** Straight past all foes. `within`: this close to a point is there. `below`: percent of the health. */
  | { do: "walk"; points: Point[]; within?: number; heal?: { slot: number; below: number } }
  /** Towards the nearest foe of those around a point, until it has noticed the player. */
  | { do: "pull"; at: Point; range: Range }
  /** Into the middle of the group that is nearest to a point. */
  | { do: "among"; at: Point; range: Range }
  /** Kill all around a point. */
  | { do: "fight"; at: Point; range?: Range }
  | OfSkill
  /** `until` all foes in earshot are this close, or `while` one is. */
  | { do: "wait"; seconds: number; until?: Range; while?: Range }
  /** The heroes stay at a point, or come back. */
  | { do: "stay"; at: Point }
  | { do: "come" }
  | { do: "loot"; rounds: number }
  | { do: "chests"; range?: Range }
  | OfExit;

/** Through an exit to the next map, which is straight ahead and close. The step ends with it. */
export interface OfExit {
  do: "exit";
  at: Point;
  map: number;
}

export interface OfSkill {
  do: "skill";
  /** The member of the team: 0 is the player. */
  who: number;
  /** From 1. */
  slot: number;
  /** The player uses it on the foe that is nearest to this point. */
  foe?: Point;
  /** The player waits up to so many seconds until it is recharged. */
  wait?: number;
  /** The player tries it until it has worked. */
  force?: true;
  /** The hero uses it on the player. */
  onYou?: true;
  /** The hero uses it so many seconds later, and the way goes on. */
  after?: number;
}

export type Doing = Part["do"];

export interface Step {
  /** Empty: it is called after what it does. */
  name: string;
  parts: Part[];
}

export interface Way {
  name: string;
  /** The number of the map that it begins on. */
  map: number;
  mode: Mode;
  /** The outpost that it begins in. */
  from: number;
  steps: Step[];
  /** The heroes use no skills but those of the steps. */
  isStill: boolean;
  team: Team;
  /** What one farms with it, if somebody has said so. */
  gives?: Farmed | undefined;
}

/** More than any way needs, but not so many that a page gets stuck with a broken link. */
const MOST_STEPS = 200;
const MOST_POINTS = 500;
/** One after the other. Whoever plays it has to load the ground of all of them. */
export const MOST_LEGS = 6;

const FORMAT = "BotsHub bot";
/** Minutes for a way that was never played, at least. */
const USUAL_DURATION = 2;
/** Seconds that a fight can take on top of the way. */
const FIGHT = 60;

// To a bot

type Fields = Record<string, unknown>;

function actionOf(part: Part): Fields {
  switch (part.do) {
    case "walk": {
      const { points, within, heal } = part;
      return { do: "run_past", points, ...(within === undefined ? {} : { precision: within }), ...(heal ? { heal } : {}) };
    }
    case "pull":
      return { do: "pull", at: part.at, range: part.range };
    case "among":
      return { do: "run_among", at: part.at, range: part.range };
    case "fight":
      return { do: "clear", at: part.at, ...(part.range === undefined ? {} : { range: part.range }) };
    case "skill": {
      const { who, slot, foe, wait, force, onYou, after } = part;
      if (who > 0) return { do: "hero_skill", hero: who, slot, ...(onYou ? { target: "player" } : {}), ...(after === undefined ? {} : { after }) };
      return { do: "use_skill", slot, ...(foe ? { foe_near: foe } : {}), ...(wait === undefined ? {} : { wait }), ...(force ? { force } : {}) };
    }
    case "wait": {
      const { seconds } = part;
      return { do: "pause", seconds, ...(part.until === undefined ? {} : { until_foes_within: part.until }), ...(part.while === undefined ? {} : { while_foes_within: part.while }) };
    }
    case "stay":
      return { do: "flag", at: part.at };
    case "come":
      return { do: "unflag" };
    case "loot":
      return { do: "loot", rounds: part.rounds };
    case "chests":
      return { do: "open_chests", ...(part.range === undefined ? {} : { range: part.range }) };
    case "exit":
      return { do: "exit", at: part.at, map: part.map };
  }
}

export interface AsBot {
  bot: Fields;
  /** The step of each action by its number in the bot, which begins with 1. Nothing for leaving the outpost. */
  stepOf: (number | undefined)[];
}

/** The slots of each hero that the steps use. The hero must not use them at another moment. */
function slotsOf({ steps }: Way): Map<number, number[]> {
  const all = new Map<number, number[]>();
  for (const { parts } of steps) {
    for (const part of parts) {
      if (part.do !== "skill" || part.who === 0) continue;
      const own = all.get(part.who) ?? [];
      if (!own.includes(part.slot)) all.set(part.who, [...own, part.slot].sort((a, b) => a - b));
    }
  }
  return all;
}

/** How long a way may take that was never played. A bot gives up after twice this time, and that must not happen on a long way. */
function minutesFor(way: Way, start: Point): number {
  const fights = way.steps.flatMap((it) => it.parts).filter((it) => it.do === "fight").length;
  return Math.max(USUAL_DURATION, (2 * secondsOf(way, start) + FIGHT * fights) / 60);
}

/** `entrance` is where it comes in from the outpost, and `minutes` how long it takes, if that is known. */
export function toBot(game: Game, way: Way, entrance: Entrance, minutes = minutesFor(way, entrance.back)): AsBot {
  const [you, ...heroes] = way.team.members;
  const actions: Fields[] = [{ do: "leave_outpost", map: way.map, way: [entrance.out], back: [entrance.back] }];
  const stepOf: AsBot["stepOf"] = [undefined, undefined];
  for (const [at, { name, parts }] of way.steps.entries()) {
    for (const part of parts) {
      actions.push({ ...actionOf(part), ...(name ? { note: name } : {}) });
      stepOf.push(at);
    }
  }
  const slots = slotsOf(way);
  const party = {
    team: "bot",
    required: true,
    heroes: heroes.map((it, at) => {
      const off = way.isStill ? "all" : slots.get(at + 1);
      return { hero: it.name, profession: it.profession, build: templateOf(game, it), ...(off ? { disabled_skills: off } : {}) };
    }),
  };
  const bot = {
    format: FORMAT,
    version: 1,
    name: way.name || "My way",
    category: "Farms",
    description: "Drawn in the route planner.",
    duration: Math.max(0.5, Math.round(minutes * 10) / 10),
    start: entrance.outpost,
    mode: way.mode,
    ...(you ? { player: [{ profession: you.profession, build: templateOf(game, you) }] } : {}),
    party: heroes.length > 0 ? party : { team: "none" },
    ends_with_death: true,
    actions,
  };
  return { bot, stepOf };
}

// From a bot

const isObject = (value: unknown): value is Fields => typeof value === "object" && value !== null && !Array.isArray(value);
const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const isPoint = (value: unknown): value is Point => Array.isArray(value) && value.length === 2 && value.every(isNumber);
const isPoints = (value: unknown): value is Point[] => Array.isArray(value) && value.length > 0 && value.length <= MOST_POINTS && value.every(isPoint);
const isRange = (value: unknown): value is Range => (isNumber(value) && value > 0) || (typeof value === "string" && Object.hasOwn(RANGES, value));
const isWhole = (value: unknown, least: number, most: number): value is number => Number.isInteger(value) && Number(value) >= least && Number(value) <= most;
const isSlot = (value: unknown): value is number => isWhole(value, 1, SLOTS);
const isTime = (value: unknown): value is number => isNumber(value) && value >= 0 && value <= 3_600;

/** Nothing if a part cannot be so. It may come from anywhere: a link, a file, or a page of an earlier version. */
function readPart(value: unknown, size: number): Part | null {
  if (!isObject(value)) return null;
  const { at, range, points, seconds } = value;
  switch (value.do) {
    case "walk": {
      const heal = isObject(value.heal) && isSlot(value.heal.slot) && isWhole(value.heal.below, 1, 99) ? { slot: value.heal.slot, below: value.heal.below } : null;
      if (!isPoints(points)) return null;
      return { do: "walk", points, ...(isNumber(value.within) && value.within >= 0 ? { within: value.within } : {}), ...(heal ? { heal } : {}) };
    }
    case "pull":
    case "among":
      return isPoint(at) && isRange(range) ? { do: value.do, at, range } : null;
    case "fight":
      return isPoint(at) ? { do: "fight", at, ...(isRange(range) ? { range } : {}) } : null;
    case "skill": {
      const { who, slot, foe, wait, force, onYou, after } = value;
      if (!isWhole(who, 0, size - 1) || !isSlot(slot)) return null;
      if (who > 0) return { do: "skill", who, slot, ...(onYou === true ? { onYou } : {}), ...(isTime(after) ? { after } : {}) };
      return { do: "skill", who, slot, ...(isPoint(foe) ? { foe } : {}), ...(isTime(wait) ? { wait } : {}), ...(force === true ? { force } : {}) };
    }
    case "wait":
      if (!isTime(seconds)) return null;
      return { do: "wait", seconds, ...(isRange(value.until) ? { until: value.until } : {}), ...(isRange(value.while) ? { while: value.while } : {}) };
    case "stay":
      return isPoint(at) ? { do: "stay", at } : null;
    case "come":
      return { do: "come" };
    case "loot":
      return isWhole(value.rounds, 1, 100) ? { do: "loot", rounds: value.rounds } : null;
    case "chests":
      return { do: "chests", ...(isRange(range) ? { range } : {}) };
    case "exit":
      return isPoint(at) && isWhole(value.map, 1, 10_000) ? { do: "exit", at, map: value.map } : null;
    default:
      return null;
  }
}

/** What a page has kept or a link has brought. Nothing if it is no way. */
export function readWay(game: Game, value: unknown): Way | null {
  if (!isObject(value) || !Array.isArray(value.steps) || value.steps.length > MOST_STEPS) return null;
  const { name, map, from, mode, isStill, gives } = value;
  const team = readTeam(game.basics, value.team);
  if (!team || typeof name !== "string" || !isWhole(map, 1, 10_000) || !isWhole(from, 1, 10_000)) return null;
  const steps: Step[] = [];
  for (const step of value.steps as unknown[]) {
    if (!isObject(step) || !Array.isArray(step.parts)) return null;
    const parts = step.parts.map((it) => readPart(it, team.members.length));
    if (parts.length === 0 || !parts.every((it) => it !== null)) return null;
    steps.push({ name: typeof step.name === "string" ? step.name.slice(0, 80) : "", parts });
  }
  if (whyNoLegs({ map, steps })) return null;
  return { name: name.slice(0, 80), map, from, mode: mode === "normal" ? "normal" : "hard", isStill: isStill === true, steps, team, ...(isFarmed(gives) ? { gives } : {}) };
}

/** The fields of a part from those of an action. Nothing for actions that a way does not have. */
function partOf(action: Fields, maps: Iterable<{ id: number; name: string }>): Fields | null {
  const { at, range } = action;
  switch (action.do) {
    case "run_past":
      return { do: "walk", points: action.points, within: action.precision, heal: action.heal };
    case "pull":
      return { do: "pull", at, range };
    case "run_among":
      return { do: "among", at, range };
    case "clear":
      return { do: "fight", at, range };
    case "use_skill":
      return { do: "skill", who: 0, slot: action.slot, foe: action.foe_near, wait: action.wait, force: action.force };
    case "hero_skill":
      return { do: "skill", who: action.hero, slot: action.slot, onYou: action.target === "player", after: action.after };
    case "pause":
      return { do: "wait", seconds: action.seconds, until: action.until_foes_within, while: action.while_foes_within };
    case "flag":
      // Some of the heroes alone cannot be drawn
      return action.heroes === undefined || action.heroes === "all" ? { do: "stay", at } : null;
    case "unflag":
      return action.heroes === undefined || action.heroes === "all" ? { do: "come" } : null;
    case "loot":
      return action.model === undefined && action.at === undefined ? { do: "loot", rounds: action.rounds ?? 1 } : null;
    case "open_chests":
      return { do: "chests", range };
    case "exit":
      // One into another part of the same map cannot be drawn
      return action.part === true ? null : { do: "exit", at, map: mapFrom(action.map, maps) };
    default:
      return null;
  }
}

/** `NAHPUI_QUARTER`, "Nahpui Quarter" or 216. */
function mapFrom(value: unknown, maps: Iterable<{ id: number; name: string }>): number | null {
  if (isNumber(value)) return value;
  if (typeof value !== "string") return null;
  const plain = (text: string) => text.toLowerCase().replace(/['’.]/g, "").replace(/[^a-z0-9]+/g, " ").trim();
  for (const { id, name } of maps) if (plain(name) === plain(value)) return id;
  return null;
}

export interface FromBot {
  way: Omit<Way, "team">;
  /** What the bot says about its party. */
  party: Farm["party"];
}

/** Throws with a reason that can be shown if it does something that a way cannot. */
export function fromBot(value: unknown, maps: Iterable<{ id: number; name: string }>): FromBot {
  if (!isObject(value) || value.format !== FORMAT || !Array.isArray(value.actions)) throw new Error("This is not the file of a way.");
  const [first, ...rest] = value.actions as unknown[];
  const leaves = isObject(first) && first.do === "leave_outpost" ? first : null;
  const all = maps instanceof Array ? maps : [...maps];
  const map = leaves && mapFrom(leaves.map, all);
  const from = mapFrom(value.start, [...OUTPOSTS].map(([id, { name }]) => ({ id, name })));
  if (!map || !from) throw new Error("Only ways that begin by leaving an outpost can be opened here, such as Mantids.");
  const heroes = isObject(value.party) && Array.isArray(value.party.heroes) ? value.party.heroes.filter(isObject) : [];
  const steps: Step[] = [];
  let last: string | null = null;
  for (const [at, action] of rest.entries()) {
    const fields = isObject(action) ? partOf(action, all) : null;
    const part = fields && readPart(fields, heroes.length + 1);
    if (!part) throw new Error(`The way cannot have action ${at + 2} of this file, "${isObject(action) ? String(action.do) : "?"}".`);
    const name = isObject(action) && typeof action.note === "string" ? action.note : "";
    // The notes of a bot say what several actions are good for together, and nothing of a step happens on the next map
    if (name && name === last && !exitOf(steps.at(-1)!)) steps.at(-1)!.parts.push(part);
    else steps.push({ name, parts: [part] });
    last = name;
  }
  const why = whyNoLegs({ map, steps });
  if (why) throw new Error(why);
  const [you] = Array.isArray(value.player) ? value.player.filter(isObject) : [];
  const member = (hero: string | null, { profession, build, equipment }: Fields): Farm["party"][number] => ({
    hero,
    profession: String(profession ?? ""),
    build: String(build ?? ""),
    gear: isObject(equipment) && Array.isArray(equipment.items) ? (equipment as unknown as Farm["party"][number]["gear"]) : null,
  });
  return {
    way: {
      name: typeof value.name === "string" ? value.name : "",
      map,
      mode: value.mode === "normal" ? "normal" : "hard",
      from,
      isStill: heroes.length > 0 && heroes.every((it) => it.disabled_skills === "all"),
      steps,
    },
    party: [...(you ? [member(null, you)] : []), ...heroes.map((it) => member(String(Array.isArray(it.hero) ? it.hero[0] : it.hero), it))],
  };
}

// Maps

/** All that happens on a map before the next one. */
export interface Leg {
  map: number;
  /** The place of its first step in the way. */
  first: number;
  steps: Step[];
  /** Where one comes in. Only the first one does not know it, because that depends on the outpost. */
  start: Point | null;
}

/** How a step ends, if it leads to another map. */
export function exitOf({ parts }: Step): OfExit | null {
  const last = parts.at(-1);
  return last?.do === "exit" ? last : null;
}

/** Where one comes out on the map behind an exit, or nothing if no exit of a map leads there. */
function behind(from: number, { at: [x, y], map }: OfExit): Point | null {
  const ways = (WAYS.get(from) ?? []).filter((it) => it.to === map);
  const near = ways.toSorted((a, b) => Math.hypot(a.x - x, a.y - y) - Math.hypot(b.x - x, b.y - y))[0];
  return near?.there ?? null;
}

/** The maps of a way, one after the other. It can come back to one of them. */
export function legsOf({ map, steps }: Pick<Way, "map" | "steps">): Leg[] {
  let leg: Leg = { map, first: 0, steps: [], start: null };
  const legs = [leg];
  for (const [at, step] of steps.entries()) {
    leg.steps.push(step);
    const exit = exitOf(step);
    if (exit) legs.push((leg = { map: exit.map, first: at + 1, steps: [], start: behind(leg.map, exit) }));
  }
  return legs;
}

/** Why nobody can go this way from map to map, or nothing. */
function whyNoLegs(way: Pick<Way, "map" | "steps">): string | null {
  if (way.steps.some(({ parts }) => parts.slice(0, -1).some((it) => it.do === "exit"))) return "Something would still have to be done on a map that the player has left.";
  const legs = legsOf(way);
  if (legs.length > MOST_LEGS) return `A way can go over ${MOST_LEGS} maps at most.`;
  if (legs.some((it) => OUTPOSTS.has(it.map))) return "The way would lead into an outpost.";
  return legs.slice(1).some((it) => it.start === null) ? "No exit leads from one map of this way to the next one." : null;
}

// Places

/** Where a part brings the player, or what it is aimed at. Nothing if it happens wherever the player is. */
export function placeOfPart(part: Part): Point | null {
  if (part.do === "walk") return part.points.at(-1)!;
  if (part.do === "pull" || part.do === "among" || part.do === "fight" || part.do === "exit") return part.at;
  return null;
}

/** Where the player is at the end of each step of a map, as far as that can be said before it was played. */
export function placesOf(steps: readonly Step[], start: Point): Point[] {
  let at = start;
  return steps.map(({ parts }) => {
    for (const part of parts) at = placeOfPart(part) ?? at;
    return at;
  });
}

/** The way on a map as it was drawn, from the start on. */
export function drawn(steps: readonly Step[], start: Point): Point[] {
  const parts = steps.flatMap((it) => it.parts);
  return [start, ...parts.flatMap((part) => (part.do === "walk" ? part.points : (placeOfPart(part) ? [placeOfPart(part)!] : [])))];
}

/** Way per second without anything that makes faster: https://wiki.guildwars.com/wiki/Movement_speed */
const SPEED = 288;

/** How long it takes on a map, as long as nobody has played it. */
function secondsOn(steps: readonly Step[], start: Point): number {
  const line = drawn(steps, start);
  const length = line.slice(1).reduce((sum, [x, y], at) => sum + Math.hypot(x - line[at]![0], y - line[at]![1]), 0);
  const waits = steps.flatMap((it) => it.parts).reduce((sum, it) => sum + (it.do === "wait" ? it.seconds : 0), 0);
  return length / SPEED + waits;
}

/** How long it takes, as long as nobody has played it. Without `start` it is not known where the outpost leads to. */
export const secondsOf = (way: Pick<Way, "map" | "steps">, start?: Point): number =>
  legsOf(way).reduce((sum, leg) => sum + secondsOn(leg.steps, leg.start ?? start ?? drawn(leg.steps, [0, 0])[1] ?? [0, 0]), 0);
