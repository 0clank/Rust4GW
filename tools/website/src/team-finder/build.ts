// The build that somebody plays: out of a team of the build editor, one of the known ones, or a code from the game.

import type { Game } from "../build-editor/numbers";
import { templateOf, withTemplate } from "../build-editor/rules";
import { newMember, readMember, type Member, type Team } from "../build-editor/team";
import type { PlayerBuild } from "../measured/known";
import { keep, readKept } from "../site/kept";
import { hashOf } from "./hash";

export interface OwnBuild extends PlayerBuild {
  /** What stands for it in the address: the key of a known build, or the code of the game. */
  address: string;
  /** Whose armor and weapons it has, if only the code is known. */
  gear?: string;
}

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
/** The same text for the same things, in whatever order they are. */
const textOf = (value: unknown) => JSON.stringify(value, (_, it: unknown) => (isObject(it) ? Object.fromEntries(Object.entries(it).sort(([a], [b]) => (a < b ? -1 : 1))) : it));

/** The same for two that play the same, whatever they are called. */
export const waysOf = ({ hero: _, name: __, ...plays }: Member) => textOf(plays);

const known = (it: PlayerBuild): OwnBuild => ({ ...it, address: it.key });
const own = (game: Game, name: string, member: Member): OwnBuild => ({ key: `own-${hashOf(waysOf(member))}`, name, member, address: templateOf(game, member) });

/** The player of each own team, and one that is in many teams only once. */
export function buildsIn(game: Game, teams: readonly Team[]): OwnBuild[] {
  const all = new Map<string, OwnBuild>();
  for (const { name, members } of teams) {
    const [player] = members;
    if (!player?.skills.some((it) => it !== 0)) continue;
    const build = own(game, name, player);
    if (!all.has(build.key)) all.set(build.key, build);
  }
  return [...all.values()];
}

/** A code has no armor and no weapons. They come from the known build that is most like it. Throws why it is not a code. */
export function buildFrom(game: Game, code: string, players: readonly PlayerBuild[]): OwnBuild {
  const member = withTemplate(game, newMember(null, "You", "warrior"), code);
  const alike = (other: Member) => Object.entries(member.points).reduce((sum, [name, rank]) => sum + Math.min(rank, other.points[name] ?? 0), 0);
  const [like] = players.filter((it) => it.member.profession === member.profession).sort((a, b) => alike(b.member) - alike(a.member));
  const elite = member.skills.map((it) => game.skills.get(it)).find((it) => it?.elite);
  const name = elite?.name ?? "Your build";
  if (!like) return own(game, name, member);
  const { armor, headgear, main, off } = like.member;
  return { ...own(game, name, { ...member, armor, headgear, main, off }), gear: like.name };
}

/** Codes of skill templates begin with this, and are at least as long. */
// https://wiki.guildwars.com/wiki/Skill_template_format: the first six bits are the type 14 and the version 0
export const looksLikeCode = (text: string) => /^O\S{15,}$/.test(text);

/** Those that have all words in their name, their class or their skills. */
export function findBuilds<T extends PlayerBuild>(game: Game, all: readonly T[], text: string, classes: readonly string[]): T[] {
  const words = text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  return all.filter(({ name, member }) => {
    if (classes.length > 0 && !classes.includes(member.profession)) return false;
    const about = [name, member.profession, ...member.skills.map((it) => (it === 0 ? "" : game.skillName(it)))].join(" ").toLowerCase();
    return words.every((it) => about.includes(it));
  });
}

const KEY = "site.build";

/** The address has only the code. The armor and the weapons stay in this browser. */
export const keepBuild = ({ address, name, member, gear }: OwnBuild) => keep(KEY, { address, name, member, gear });

/** What the address says. Nothing if it is no build. */
export function buildAt(game: Game, address: string | null, players: readonly PlayerBuild[]): OwnBuild | null {
  if (address === null) return null;
  const one = players.find((it) => it.key === address);
  if (one) return known(one);
  const kept = readKept(KEY);
  if (isObject(kept) && kept.address === address) {
    const member = readMember(game.basics, kept.member);
    if (member) return { ...own(game, String(kept.name), member), address, ...(typeof kept.gear === "string" ? { gear: kept.gear } : {}) };
  }
  try {
    return buildFrom(game, address, players);
  } catch {
    return null;
  }
}

export const knownBuilds = (players: readonly PlayerBuild[]) => players.map(known);
