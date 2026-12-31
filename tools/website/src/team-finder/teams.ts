// The teams that play on a map, made of what is known and what this browser has tried.

import type { GameMap } from "../build-editor/facts";
import { readTeam, type Mode, type Team } from "../build-editor/team";
import { candidates, mostOn, playerBuilds, shrunk, type Candidate, type PlayerBuild } from "../measured/known";
import type { MeasuredPlace } from "../measured/measured";
import { better, NOTHING } from "../measured/results";
import { slugOf } from "../site/data";
import { waysOf, type OwnBuild } from "./build";
import { fit, isFitting, type LeftOut } from "./fit";
import { hashOf } from "./hash";
import type { Have } from "./have";
import type { Known } from "./known";
import type { Found, Knowing } from "../leaderboard/leaderboard";
import { nameOfTeam } from "../leaderboard/words";
import { FIRST_SEED, type Entry } from "./search";
import { madeHere, type Played } from "./store";

const EVERYBODY = 8;

/** The known teams, in the size that can go there. */
export function teamsFor({ game, presets, experiments, overview }: Known, place: GameMap, mode: Mode): Candidate[] {
  const most = mostOn(place);
  return candidates(game, presets, experiments, place.id).map((it) => {
    const own = { ...it, team: { ...it.team, mode } };
    const { length } = own.team.members;
    if (length <= most) return own;
    const members = overview?.smaller[most]?.[own.key] ?? Array.from({ length: most }, (_, at) => at);
    return most < EVERYBODY ? shrunk(own, members) : own;
  });
}

/** All ways to play oneself, those first that did the best with the same heroes. */
export function waysToPlay({ game, presets, experiments, players }: Known): PlayerBuild[] {
  const results = new Map(players?.builds.map((it) => [it.key, it]));
  return playerBuilds(game, presets, experiments).sort((a, b) => better(results.get(a.key) ?? NOTHING, results.get(b.key) ?? NOTHING));
}

/** A team of the build editor. */
export interface YourTeam {
  team: Team;
  where: "saved" | "open";
}

const playOf = ({ members }: Team) => members.map(waysOf).join();
export const playsAs = (one: Team, other: Team) => playOf(one) === playOf(other);

/** Those that are saved, and the open one if it is neither one of them nor a known one. Teams without any skill are not worth a run. */
export function yourTeams(saved: readonly Team[], open: Team | null, known: readonly Candidate[]): YourTeam[] {
  const all = new Map<string, YourTeam>();
  const add = (team: Team, where: YourTeam["where"]) => {
    const isEmpty = team.members.every((it) => it.skills.every((id) => id === 0));
    if (!isEmpty && !all.has(playOf(team))) all.set(playOf(team), { team, where });
  };
  for (const team of saved) add(team, "saved");
  if (open && !known.some((it) => playOf(it.team) === playOf(open))) add(open, "open");
  return [...all.values()];
}

/** Teams of the leaderboards that are no known ones. */
export function teamsFound({ game }: Known, found: Found, place: GameMap, mode: Mode): Candidate[] {
  const heroes = new Map(game.facts.heroes.map((it) => [it.id, it.name]));
  return found.others.flatMap(({ id, name, by, team: value }) => {
    const read = readTeam(game.basics, value);
    if (!read || read.members.length > mostOn(place)) return [];
    const members = read.members.map((it) => ({ ...it, name: it.hero === null ? "You" : (heroes.get(it.hero) ?? "Hero") }));
    const full = `${nameOfTeam({ name, members })}${by ? `, by ${by}` : ", from the leaderboard"}`;
    return [{ key: `leaderboard-${id}`, team: { ...read, name: full, members, map: place.id, farm: null, mode } }];
  });
}

export interface Teams {
  entries: Entry[];
  leftOut: LeftOut[];
}

export interface About {
  have: Have;
  mine: ReadonlySet<string>;
  measured: MeasuredPlace | null;
  /** What the leaderboards know of these teams, by their keys. */
  found?: ReadonlyMap<string, Knowing>;
  played: Played;
  /** What one plays in every team. */
  build: OwnBuild | null;
  yours: readonly YourTeam[];
  place: GameMap;
  mode: Mode;
}

export function entriesOf({ game }: Known, teams: readonly Candidate[], players: readonly PlayerBuild[], { have, mine, measured, found, played, build, yours, place, mode }: About): Teams {
  const known = new Map(measured?.teams.map((it) => [it.key, it]));
  const fits = teams.map((it) => fit(game, it, have, mine, players, build));
  const entries = fits.filter(isFitting).map(({ key, from, name, team, isMeasured }): Entry => {
    const measured = known.get(from) ?? NOTHING;
    const now = found?.get(from);
    // The leaderboards are about the simulation of today, and our own runs maybe about an earlier one
    const isFound = now !== undefined && now.result.runs >= measured.runs;
    const before = isFound ? now.result : measured;
    const first = isFound && isMeasured ? now.next : undefined;
    const kept = played[key];
    // Once others have got further, the own runs are among theirs
    const isOwn = kept !== undefined && (kept.first ?? FIRST_SEED) === (first ?? FIRST_SEED);
    const { own, costs } = isOwn ? kept : { own: NOTHING, costs: [] };
    return { key, name, team, known: isMeasured ? before : NOTHING, hint: before, own, ...(first === undefined ? {} : { first }), costs, changes: [] };
  });
  // Those that were made here had a build for the player, and keep it
  const made = madeHere(game.basics, played)
    .filter((it) => !build || waysOf(it.team.members[0]!) === waysOf(build.member))
    .flatMap((it) => {
      const fitting = fit(game, it, have, mine, [], build);
      return isFitting(fitting) ? [{ ...it, team: fitting.team }] : [];
    });
  // One's own teams play as they are saved, whatever else is chosen
  const most = mostOn(place);
  const own = yours.map(({ team, where }) => {
    const { name, members } = team;
    const key = `yours-${slugOf(name)}-${hashOf(JSON.stringify([members, team.consumables, team.blessings, team.stones, team.titles]))}`;
    return { key, name, team: { ...team, map: place.id, farm: null, mode }, where };
  });
  const fitting = own.filter((it) => it.team.members.length <= most);
  const yourEntries = fitting.map(({ key, name, team, where }): Entry => {
    const { own = NOTHING, costs = [] } = played[key] ?? {};
    return { key, name, team, known: NOTHING, hint: NOTHING, own, costs, changes: [], yours: where };
  });
  const tooLarge = own.filter((it) => !fitting.includes(it)).map(({ key, name, team }): LeftOut => ({ key, name, why: `${team.members.length} people, and only ${most} can go there`, isYours: true }));
  return { entries: [...yourEntries, ...made, ...entries], leftOut: [...tooLarge, ...fits.filter((it): it is LeftOut => !isFitting(it))] };
}
