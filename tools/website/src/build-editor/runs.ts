// What the simulation tells about its runs, and what can be read from it: why a team failed, and what each skill was good for.

import type { Filmed } from "../cinema/film";
import { plain } from "../site/words";
import type { Details, Seen } from "./events";
import type { Game } from "./numbers";
import type { Member, Team } from "./team";
import { wordsOfSet } from "./words";

/** For one press of the button. The server on the own computer plays no more either: MOST_RUNS in server/simulate.ts. */
export const MOST_RUNS = 20;
export const HIGHEST_SEED = 1_000_000;

/** See crates/gw-simulate/src/statistics.rs. Times are in milliseconds since the start. */
export interface OfSkill {
  used: number;
  failed: number;
  hits: number;
  damage: number;
  /** By conditions and hexes, bit by bit. */
  worn_down: number;
  healing: number;
  energy_paid: number;
  energy_got: number;
}

export interface OfMember {
  deaths: number;
  interrupted: number;
  knocked_down: number;
  taken: number;
  was_healed: number;
  mean_energy: number;
  most_energy: number;
  /** Percent of the time in fights with fewer than 5 points. */
  without_energy: number;
  skills: Record<string, OfSkill>;
  /** Percent of the time in fights. */
  effects: Record<string, number>;
  /** By their numbers, and only of somebody with more than one weapon set. */
  sets: Record<string, OfSet>;
}

export interface OfSet {
  taken: number;
  /** Percent of the time in fights. */
  worn: number;
}

export interface Death {
  t: number;
  member: number;
  /** Runs from before 2027 do not have it. */
  at?: [number, number];
  by: string | null;
  skill: number;
  hits: { before: number; by: string; skill: number; points: number }[];
}

export interface Fight {
  from: number;
  to: number;
  at: [number, number];
  dealt: number;
  taken: number;
  healed: number;
  killed: Record<string, number>;
  deaths: Death[];
  used: [t: number, member: number, skill: number][];
}

export interface OfKind {
  name: string;
  level: number;
  to_party: number;
  to_others: number;
  kills: number;
  skills: Record<string, OfSkill>;
}

export interface Foe {
  kind: number;
  /** Where it was when. In between it walked straight, and after the last one it stayed. */
  way: [t: number, x: number, y: number][];
  died: number | null;
  /** The member of the party or the kind of foe that killed it. */
  by: { member: number } | { kind: number } | null;
  /** The bot leaves it alone. */
  aside?: boolean;
}

/** How a mission went. Times are in seconds. */
export interface Mission {
  won: number | null;
  /** "Master's reward". */
  reward: string | null;
  lost: { at: number; why: string } | null;
  goals: { name: string; reached: number | null }[];
  steps: { name: string; at: number }[];
}

/** Browsers keep these. If something in it changes, so does the `version` of everything that has runs: site/kept.ts. */
export interface Run {
  is: "run";
  seed: number;
  error: string | null;
  mission: Mission | null;
  /** Only the foes that the bot wants to kill count, and the run went well if it came to its end. */
  is_farm: boolean;
  seconds: number;
  way: number;
  killed: number;
  left: number;
  hidden: number;
  members: OfMember[];
  fights: Fight[];
  kinds: OfKind[];
  foes: Foe[];
  shrines: [t: number, at: [number, number]][];
  /** When the party came to which map. A farm can go over several ones. */
  maps: [t: number, map: number][];
  /** When the bot began which of its actions, counted from 1. */
  actions: [t: number, action: number][];
  looks: { every: number; at: [number, number][]; health: number[][]; energy: number[][] };
  /** Everybody who was there. */
  seen: Seen[];
  details: Details;
}

export interface Ground {
  is: "map";
  id: number;
  start: [number, number];
  shrines: [number, number][];
  /** y, left and right of the upper side, and then of the lower side. */
  pieces: [number, number, number, number, number, number][];
}

export type Line =
  | Ground
  | Run
  // Only in the browser, until it has the files
  | { is: "loading" }
  // Only if it was asked for
  | Filmed
  | { is: "progress"; seed: number; seconds: number; killed: number; left: number }
  | { is: "end"; missing: Record<string, string[]> }
  | { is: "failed"; error: string };

export interface Asked {
  runs: number;
  seed: number;
  /** What plays instead of the usual bot of the map, or of the farm: docs/bot-format.md. */
  bot?: object | undefined;
  /** The other maps that this bot goes to. */
  others?: number[];
  /** Also tells where everybody was all the time. */
  film?: boolean;
}

/** Plays the team on the own computer, by the server of the page, and hands over each line as soon as it is there. */
export async function simulate(
  game: Game,
  team: Team,
  { runs, seed, bot, film }: Asked,
  hear: (line: Line) => void,
  signal: AbortSignal,
): Promise<void> {
  const wanted = { map: team.farm ?? team.map, mode: team.mode, runs, seed, party: game.partyFile(team), bot, film };
  await askServer(wanted, (line) => hear(JSON.parse(line) as Line), signal);
}

/** Lets the server of the page play something: server/simulate.ts */
export async function askServer(wanted: object, hear: (line: string) => void, signal: AbortSignal): Promise<void> {
  const answer = await fetch("/simulate", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(wanted),
    signal,
  });
  if (!answer.body) throw new Error("The simulation gave no answer.");
  const reader = answer.body.pipeThrough(new TextDecoderStream()).getReader();
  let left = "";
  for (;;) {
    const { done, value } = await reader.read();
    const lines = (left + (value ?? "")).split("\n");
    left = done ? "" : lines.pop()!;
    for (const line of lines.filter((it) => it.trim() !== "")) hear(line);
    if (done) return;
  }
}

/** The mission is won, the map has no foe left, or the bot of a farm came to its end and killed somebody. */
export const isSuccess = ({ mission, is_farm, killed, left, error }: Run) =>
  mission ? mission.won !== null : error === null && (is_farm ? killed > 0 : left === 0);

/** Where the bot of a farm stopped, and why: "action 39 (Picking up the loot) failed: the player died", as gw-json says it. */
function stopOf({ error }: Run): string | null {
  if (error === null) return null;
  const [, step, why] = /^action \d+ \((.*?)\) failed: (.*)$/s.exec(error) ?? [];
  return plain(step ? `The run stopped at "${step}": ${why}.` : `The run stopped: ${error}.`);
}

/** "Run 2". `first` is the seed of the first one. */
export const capitalRun = (run: Run, first: number) => `Run ${run.seed - first + 1}`;

/** Where a foe was at some time, or where it lies dead. */
export function placeOf({ way, died }: Foe, now: number): [x: number, y: number] {
  const t = Math.min(now, died ?? Infinity);
  const next = way.findIndex((it) => it[0] > t);
  const [from, x, y] = way.at(next < 0 ? -1 : Math.max(0, next - 1)) ?? [0, 0, 0];
  if (next <= 0) return [x, y];
  const [to, toX, toY] = way[next]!;
  const part = (t - from) / (to - from);
  return [x + (toX - x) * part, y + (toY - y) * part];
}

/** Foes of armies that are at war kill each other. */
export const isKilledByFoes = ({ died, by }: Foe) => died !== null && by !== null && "kind" in by;

/** Seconds until it was over. The party can wait for a while after a mission was lost. */
export const lengthOf = ({ mission, seconds }: Run) => mission?.won ?? mission?.lost?.at ?? seconds;

export function endOf(run: Run): string {
  const { mission } = run;
  if (mission?.won) return `Won, ${mission.reward?.toLowerCase()}`;
  if (mission?.lost) return `Lost, because ${mission.lost.why}`;
  if (run.is_farm) return isSuccess(run) ? "Done" : run.error?.includes("the player died") ? "Died" : run.error ? "Stopped" : "Nobody killed";
  if (isSuccess(run)) return "Cleared";
  if (run.error?.includes("wiped")) return "Gave up";
  if (run.error) return `Stopped: ${plain(run.error)}`;
  return mission ? "Not won" : `${count(run.left, "foe")} not reached`;
}

const all = <T>(items: T[], of: (item: T) => number) => items.reduce((sum, it) => sum + of(it), 0);

export const damageOf = (skill: OfSkill) => skill.damage + skill.worn_down;
export const damageBy = (member: OfMember) => all(Object.values(member.skills), damageOf);
export const healingBy = (member: OfMember) => all(Object.values(member.skills), (it) => it.healing);
export const deathsIn = (run: Run) => all(run.members, (it) => it.deaths);
export const secondsInFights = (run: Run) => all(run.fights, (it) => it.to - it.from) / 1_000;

export function clock(milliseconds: number): string {
  const seconds = Math.round(milliseconds / 1_000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

export const number = (value: number) => Math.round(value).toLocaleString("en-US");
export const tenths = (value: number) => (Math.round(value * 10) / 10).toLocaleString("en-US");
export const count = (value: number, one: string, many = `${one}s`) => `${number(value)} ${value === 1 ? one : many}`;

/** "4 Red Yetis and a Longhair Yeti", in the order of how many they are. */
export function listOf(names: Record<string, number>, most = 3): string {
  const sorted = Object.entries(names).sort(([, a], [, b]) => b - a);
  const shown = sorted.slice(0, most).map(([name, times]) => `${times} ${name}`);
  const others = all(sorted.slice(most), ([, times]) => times);
  if (others > 0) shown.push(count(others, "other"));
  return shown.length > 1 ? `${shown.slice(0, -1).join(", ")} and ${shown.at(-1)}` : (shown[0] ?? "nobody");
}

/** One thing that stands out in a run. The worst ones come first. */
export interface Finding {
  is: "bad" | "fair" | "good";
  text: string;
}

/** Healing below this part of what the party lost cannot keep it alive for long. */
const LITTLE_HEALING = 0.6;
/** Percent of the time in fights. */
const OFTEN_WITHOUT_ENERGY = 30;
const OFTEN_STOPPED = 10;
const OFTEN_DEAD = 3;
/** A skill with a use in fewer fights than this is hardly worth its place. */
const HARDLY_USED = 0.1;
/** After fewer than these nobody can say what is useless. */
const ENOUGH_FIGHTS = 3;

/** The player was dead in the end, and of the heroes who were still alive none could resurrect. The bot gives up then. */
// survival.rs: is_party_wiped
export function isStranded({ error, looks }: Pick<Run, "error" | "looks">): boolean {
  const [you, ...others] = looks.health.at(-1) ?? [];
  return error?.includes("wiped") === true && you === 0 && others.some((health) => health > 0);
}

export function findings(game: Game, team: Team, run: Run): Finding[] {
  const found: Finding[] = [];
  const add = (is: Finding["is"], text: string) => found.push({ is, text });
  const deaths = run.fights.flatMap((fight) => fight.deaths.map((death) => ({ ...death, fight })));
  const taken = all(run.members, (it) => it.taken);
  const healed = all(run.members, (it) => it.was_healed);
  const size = run.members.length;

  // https://wiki.guildwars.com/wiki/Party_defeated: when all are dead at the same time
  const { mission } = run;
  const isAlone = isStranded(run);
  if (isAlone) add("bad", "You died, and none of the heroes who were still alive can resurrect, so the run was over. Give more of them a skill for it.");
  const isEnd = (run.error?.includes("wiped") && !isAlone) || mission?.lost?.why === "the whole party died";
  const wipes = run.shrines.length + (isEnd ? 1 : 0);
  const firstDead = deaths[0];
  if (wipes > 0 && firstDead) {
    const last = run.fights.find((fight) => new Set(fight.deaths.map((it) => it.member)).size === size) ?? firstDead.fight;
    const who = Object.keys(last.killed).length > 0 ? `, after it had killed ${listOf(last.killed)}` : ", and it had killed nobody";
    add("bad", `The whole party died ${wipes === 1 ? "once" : `${wipes} times`}. The first time was in the fight at ${clock(last.from)}${who}.`);
  }
  const stopped = run.is_farm && stopOf(run);
  if (stopped) add("bad", stopped);
  if (mission?.lost) add("bad", `The mission was lost after ${clock(mission.lost.at * 1_000)}, because ${mission.lost.why}.`);
  if (mission && !mission.won) {
    const missed = mission.goals.filter((it) => it.reached === null).map((it) => it.name);
    if (missed.length > 0) add("bad", `Not reached: ${missed.join(", ")}.`);
  }
  if (mission?.won) add("good", `The mission was won after ${clock(mission.won * 1_000)}. That gives the ${mission.reward?.toLowerCase()}.`);
  // Nobody has to kill all foes of a mission
  if (run.left > 0 && !mission) {
    const left: Record<string, number> = {};
    for (const foe of run.foes.filter((it) => it.died === null && !it.aside)) {
      const { name } = run.kinds[foe.kind]!;
      left[name] = (left[name] ?? 0) + 1;
    }
    add("bad", `${count(run.left, "foe")} ${run.left === 1 ? "is" : "are"} still alive: ${listOf(left)}.`);
  }
  const worst = [...run.kinds].sort((a, b) => b.to_party - a.to_party)[0];
  if (worst && worst.to_party > 0 && deaths.length > 0) {
    const [skill, numbers] = Object.entries(worst.skills).sort(([, a], [, b]) => damageOf(b) - damageOf(a))[0] ?? [];
    const with_ = numbers && Number(skill) !== 0 ? `, mostly with ${game.skillName(Number(skill))}` : ", mostly with plain attacks";
    const part = Math.round((100 * worst.to_party) / Math.max(1, taken));
    add("bad", `${worst.name} did ${part}% of the damage to the party${with_}.`);
  }
  if (deaths.length > 0 && taken > 0 && healed < taken * LITTLE_HEALING) {
    const how = healed < 1 ? "nobody healed it" : `was healed for only ${number(healed)}`;
    add("bad", `The party lost ${number(taken)} health in hits, and ${how}.`);
  }
  const died = run.members
    .map((member, at) => ({ name: team.members[at]?.name ?? `Member ${at + 1}`, deaths: member.deaths }))
    .filter((it) => it.deaths >= OFTEN_DEAD)
    .sort((a, b) => b.deaths - a.deaths);
  if (died.length > 0) add("bad", `Died most often: ${died.map((it) => `${it.name} (${it.deaths} times)`).join(", ")}.`);
  run.members.forEach((member, at) => {
    const name = team.members[at]?.name ?? `Member ${at + 1}`;
    if (member.without_energy >= OFTEN_WITHOUT_ENERGY) {
      add("bad", `${name} had fewer than 5 energy for ${Math.round(member.without_energy)}% of the time in fights.`);
    }
    if (member.interrupted + member.knocked_down >= OFTEN_STOPPED) {
      add("fair", `${name} was interrupted ${member.interrupted} times and knocked down ${member.knocked_down} times.`);
    }
  });
  for (const [at, member] of team.members.entries()) {
    const idle = unused(game, member, run, at);
    if (idle.length > 0) {
      const names = idle.map((id) => game.skillName(id)).join(", ");
      add("fair", `${member.name} hardly used ${names}.`);
    }
  }
  const [you] = team.members;
  const isLong = run.fights.length >= ENOUGH_FIGHTS;
  you?.otherSets.forEach((set, at) => {
    const number = at + 2;
    const isTaken = (run.members[0]?.sets[number]?.taken ?? 0) > 0;
    // It is good if the moment for one against danger never comes
    const isForMoments = set.uses.some((it) => it === "low_energy" || it === "danger" || it === "out_of_reach");
    if (isLong && !isTaken && !isForMoments) add("fair", `${you.name} never took weapon set ${number}, ${wordsOfSet(set)}.`);
  });
  if (deaths.length === 0) {
    if (isSuccess(run)) add("good", "Nobody died.");
  } else if (wipes === 0 && !mission?.lost && !stopped) {
    add("good", `The party never died as a whole. ${count(deaths.length, "single death")} did not stop it.`);
  }
  if (healed >= taken && taken > 0 && !stopped) {
    add("good", `Healing made up for all ${number(taken)} health that hits took from the party.`);
  }
  const best = run.members.map((own, at) => ({ own, at, damage: damageBy(own) })).sort((a, b) => b.damage - a.damage)[0];
  if (best && best.damage > 0 && size > 1) {
    const [skill] = Object.entries(best.own.skills).sort(([, a], [, b]) => damageOf(b) - damageOf(a))[0]!;
    const part = Math.round((100 * best.damage) / all(run.members, damageBy));
    const how = skill === "0" ? "attacks" : game.skillName(Number(skill));
    add("good", `${team.members[best.at]?.name} did the most damage, ${part}% of all, and most of that with ${how}.`);
  }
  const order = { bad: 0, fair: 1, good: 2 };
  return found.sort((a, b) => order[a.is] - order[b.is]);
}

/** Skills that were used in fewer than a tenth of the fights. Those that bring back the dead only count if somebody else died. */
function unused(game: Game, member: Member, run: Run, at: number): number[] {
  const own = run.members[at];
  if (!own || run.fights.length < ENOUGH_FIGHTS) return [];
  const isRevival = (id: number) => game.skills.get(id)?.effects.some((it) => it.text.startsWith("resurrect")) ?? false;
  const isUnused = (id: number) => (own.skills[id]?.used ?? 0) < run.fights.length * HARDLY_USED;
  const isNeeded = (id: number) => !isRevival(id) || deathsIn(run) > own.deaths;
  return member.skills.filter((id) => id !== 0 && isUnused(id) && isNeeded(id));
}
