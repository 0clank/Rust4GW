// The teams that play on a map, made of what is known and what this browser has tried.

import type { GameMap } from "../build-editor/facts";
import type { Mode } from "../build-editor/team";
import { candidates, mostOn, playerBuilds, shrunk, type Candidate, type PlayerBuild } from "../measured/known";
import type { MeasuredMap } from "../measured/measured";
import { better, NOTHING } from "../measured/results";
import { fit, isFitting, type LeftOut } from "./fit";
import type { Have } from "./have";
import type { Known } from "./main";
import type { Entry } from "./search";
import { madeHere, type Played } from "./store";

const EVERYBODY = 8;

/** The known teams, in the size that can go there. */
export function teamsFor({ game, presets, experiments, overview }: Known, place: GameMap, mode: Mode): Candidate[] {
  const most = place.party ?? mostOn(place.id);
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

export interface Teams {
  entries: Entry[];
  leftOut: LeftOut[];
}

export function entriesOf(
  { game }: Known,
  teams: readonly Candidate[],
  players: readonly PlayerBuild[],
  { have, mine, measured, played }: { have: Have; mine: ReadonlySet<string>; measured: MeasuredMap | null; played: Played },
): Teams {
  const known = new Map(measured?.teams.map((it) => [it.key, it]));
  const fits = teams.map((it) => fit(game, it, have, mine, players));
  const entries = fits.filter(isFitting).map(({ key, from, name, team, isMeasured }): Entry => {
    const { own = NOTHING, costs = [] } = played[key] ?? {};
    const before = known.get(from) ?? NOTHING;
    return { key, name, team, known: isMeasured ? before : NOTHING, hint: before, own, costs, changes: [] };
  });
  const made = madeHere(game.basics, played).flatMap((it) => {
    const fitting = fit(game, it, have, mine, []);
    return isFitting(fitting) ? [{ ...it, team: fitting.team }] : [];
  });
  return { entries: [...made, ...entries], leftOut: fits.filter((it): it is LeftOut => !isFitting(it)) };
}
