// Links that carry a team, and maybe the simulation that somebody wants to show. The server stores nothing of them: whoever opens one
// plays the simulation again.

import type { Game } from "./numbers";
import { templateOf } from "./rules";
import { HIGHEST_SEED, MOST_RUNS } from "./runs";
import { PIECES, readTeam, USES, USUAL_PET, type Held, type Member, type Team } from "./team";
import { readTemplate } from "./template";

export interface Shared {
  team: Team;
  /** `null` if the link only has the team. */
  simulation: { runs: number; seed: number } | null;
}

/** The first number of what is packed. It gets higher when the order below changes, but not when something new comes last. */
const VERSION = 2;

/** Whoever makes a link decides how much comes out of it. A full team has less than a hundredth of it. */
const MOST_BYTES = 1_000_000;

/** The part of the address after the page. Many programs cut messages at 2,000 characters, so it is kept short. */
export async function linkTo(game: Game, { team, simulation }: Shared): Promise<string> {
  const numbers = simulation ? `&runs=${simulation.runs}&chance=${simulation.seed}` : "";
  return `#team=${await pack(shortened(game, team))}${numbers}`;
}

/** `null` if this is no link to a team, and "broken" if it cannot be read. */
export async function readLink(game: Game, hash: string): Promise<Shared | "broken" | null> {
  const parts = new URLSearchParams(hash.replace(/^#/, ""));
  const code = parts.get("team");
  if (code === null) return null;
  const team = readShort(game, await unpack(code));
  if (!team) return "broken";
  const runs = numberIn(parts.get("runs"), 1, MOST_RUNS);
  const seed = numberIn(parts.get("chance"), 0, HIGHEST_SEED) ?? 0;
  return { team, simulation: runs === null ? null : { runs, seed } };
}

function numberIn(text: string | null, least: number, most: number): number | null {
  return text !== null && /^\d{1,9}$/.test(text) ? Math.min(most, Math.max(least, Number(text))) : null;
}

/** Letters for an address. */
export async function pack(value: unknown): Promise<string> {
  const bytes = new TextEncoder().encode(JSON.stringify(value));
  const small = await new Response(new Blob([bytes]).stream().pipeThrough(new CompressionStream("deflate-raw"))).arrayBuffer();
  const letters = Array.from(new Uint8Array(small), (byte) => String.fromCharCode(byte)).join("");
  return btoa(letters).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

/** What was packed, or `null` if it cannot be read. */
export async function unpack(code: string): Promise<unknown> {
  try {
    const letters = atob(code.replaceAll("-", "+").replaceAll("_", "/"));
    const small = new Blob([Uint8Array.from(letters, (it) => it.charCodeAt(0))]).stream();
    let [json, count] = ["", 0];
    const decoder = new TextDecoder();
    const reader = small.pipeThrough(new DecompressionStream("deflate-raw")).getReader();
    for (let part = await reader.read(); !part.done; part = await reader.read()) {
      count += part.value.length;
      if (count > MOST_BYTES) {
        await reader.cancel();
        return null;
      }
      json += decoder.decode(part.value, { stream: true });
    }
    return JSON.parse(json + decoder.decode()) as unknown;
  } catch {
    return null;
  }
}

/** A team from a link, or nothing if it cannot be one. */
export function readShort(game: Game, value: unknown): Team | null {
  try {
    // The first links had the team just as it is saved
    return readTeam(game.basics, Array.isArray(value) ? lengthened(game, value) : value);
  } catch {
    return null;
  }
}

/** The team as it is in links. */
export function shortened(game: Game, team: Team): unknown[] {
  // The last ones are left out of most links
  const isNormal = team.mode === "normal" ? 1 : 0;
  const last = team.farm ? [isNormal, team.farm] : isNormal ? [1] : [];
  const lower = game.basics.titles.filter((it) => team.titles[it.name] !== it.highest);
  return [
    VERSION,
    team.name,
    team.notes,
    team.map,
    team.consumables,
    team.blessings,
    team.stones,
    Object.fromEntries(lower.map((it) => [it.name, team.titles[it.name]])),
    team.members.map((it) => shortMember(game, it)),
    ...last,
  ];
}

function shortMember(game: Game, member: Member): unknown[] {
  const armor = PIECES.flatMap((piece) => [member.armor[piece].insignia ?? 0, member.armor[piece].rune ?? 0]);
  const held = (it: Held | null) =>
    it && [it.weapon, it.attribute, it.needs, it.prefix, it.suffix, it.inscription, it.inherent, it.customised].map((own) => own ?? 0);
  const { skills, pet, otherSets } = member;
  const sets = otherSets.map((it) => [
    held(it.main),
    held(it.off),
    it.uses.map((use) => USES.indexOf(use)),
    it.skills.map((id) => skills.indexOf(id)).filter((slot) => slot >= 0),
  ]);
  const isUsual = pet.kind === USUAL_PET.kind && pet.evolution === USUAL_PET.evolution;
  // Most members have none of it
  const more = isUsual ? (sets.length > 0 ? [sets] : []) : [sets, pet.kind, pet.evolution];
  return [member.hero, member.name, templateOf(game, member), member.headgear, armor, held(member.main), held(member.off), ...more];
}

/** What [`readTeam`] understands, which also looks whether all of it can be. */
function lengthened(game: Game, value: unknown[]): unknown {
  const [version, name, notes, map, consumables, blessings, stones, titles, members, isNormal, farm] = value;
  if (version !== VERSION || !Array.isArray(members)) return null;
  const mode = isNormal === 1 ? "normal" : "hard";
  return { name, notes, map, farm, mode, consumables, blessings, stones, titles, members: members.map((it) => longMember(game, it as unknown[])) };
}

function longMember(game: Game, [hero, name, code, headgear, armor, main, off, sets, kind, evolution]: unknown[]): unknown {
  const { primary, secondary, attributes, skills } = readTemplate(String(code));
  const nameOf = (id: number) => game.facts.professions.find((it) => it.id === id)?.name;
  const attributeNames = new Map([...game.attributeIds].map(([own, id]) => [id, own]));
  const worn = armor as unknown[];
  const held = (it: unknown) => {
    if (!Array.isArray(it)) return null;
    const [weapon, attribute, needs, prefix, suffix, inscription, inherent, customised] = it as unknown[];
    return { weapon, attribute, needs, prefix, suffix, inscription, inherent, customised };
  };
  const longSet = ([main, off, uses, slots]: unknown[]) => ({
    main: held(main),
    off: held(off),
    uses: (uses as number[]).map((at) => USES[at]),
    skills: (slots as number[]).map((slot) => skills[slot]),
  });
  return {
    hero,
    name,
    profession: nameOf(primary),
    secondary: nameOf(secondary),
    skills,
    points: Object.fromEntries(attributes.map(([id, rank]) => [attributeNames.get(id) ?? "", rank])),
    headgear,
    armor: Object.fromEntries(PIECES.map((piece, at) => [piece, { insignia: worn[2 * at], rune: worn[2 * at + 1] }])),
    main: held(main),
    off: held(off),
    otherSets: Array.isArray(sets) ? sets.map((it) => longSet(it as unknown[])) : [],
    pet: { kind, evolution },
  };
}
