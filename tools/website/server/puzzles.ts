// The puzzle fights as contests, one of each puzzle in each month, and what their pages show: src/puzzles

import type { Mine } from "../src/contest/contest.ts";
import type { Puzzle } from "../src/puzzles/puzzles.ts";
import { contestOf, contestWithId, frozenOf, KIND, monthBefore, monthOf, puzzlesIn, timesOf } from "../src/puzzles/season.ts";
import type { OwnEntry, PuzzlePage, PuzzleShown, PuzzlesPage } from "../src/puzzles/shown.ts";
import type { Point } from "../src/site/board.tsx";
import type { FoeOf } from "../src/site/data.ts";
import { nameOfMap } from "../src/site/now.ts";
import { mineIn, ranking, type Kind } from "./contests.ts";
import { freeze, playableVersion } from "./frozen.ts";
import type { Knows } from "./knows.ts";
import type { Store } from "./store/open.ts";

const DAY = 24 * 60 * 60_000;
/** So long after the end of a month, entries of its last minutes are still checked. */
const LAST_CHECKS = 2 * DAY;
/** Teams of the month before. */
const SHOWN_BEFORE = 3;

export const PUZZLE_FIGHTS: Kind = {
  name: KIND,
  find: async (_, id) => contestWithId(id),
  begin: async (store, source, _, now) => {
    const month = monthOf(now);
    await freeze(store, source, frozenOf(month), puzzlesIn(month).map((it) => it.map));
  },
  running: async (_, now) => {
    const month = monthOf(now);
    const months = now < timesOf(month).opens + LAST_CHECKS ? [month, monthBefore(month)] : [month];
    return months.flatMap((it) => puzzlesIn(it).map((puzzle) => contestOf(puzzle, it)));
  },
  // One can still watch the fights of the month before
  frozen: async (_, now) => [monthOf(now), monthBefore(monthOf(now))].map(frozenOf),
};

const pointOf = ([, , , x, y]: FoeOf["spots"][number]): Point => [Math.round(x), Math.round(y)];

/** Nothing if our database does not know its boss or its map any more. */
async function shownOf(knows: Pick<Knows, "file">, { slug, boss: name, map: id, mode, way }: Puzzle): Promise<PuzzleShown | null> {
  const [{ maps }, { foes, skills }] = await Promise.all([knows.file("maps"), knows.file("foes")]);
  const map = maps.find((it) => it.id === id);
  const hard = mode === "hard" ? 1 : 0;
  const isHere = ([map, isHard]: FoeOf["spots"][number]) => map === id && isHard === hard;
  const boss = foes.find((it) => it.name === name && it.spots.some(isHere)) ?? foes.find((it) => it.name === name);
  const at = way?.to ?? boss?.spots.filter(isHere).map(pointOf)[0];
  if (!map || !boss || !at) return null;
  const [normal, inHard] = boss.levels[0] ?? [null, null];
  return {
    slug,
    boss: {
      slug: boss.slug,
      profession: boss.profession,
      level: (hard && inHard) || normal,
      picture: boss.picture,
      skills: [...new Set(boss.skills.map(([at]) => at))].map((at) => skills[at]!).map(({ name, profession, elite }) => ({ name, profession, elite })),
    },
    map: { id, slug: map.slug, name: nameOfMap(map), hasGround: map.hasGround },
    at,
    foes: foes.filter((it) => it !== boss).flatMap((it) => it.spots.filter(isHere).map(pointOf)),
  };
}

/** A puzzle that our database does not know any more is left out, so that the others still work. */
export async function puzzlesPage(store: Store, knows: Pick<Knows, "file">, me: string | null, now = Date.now()): Promise<PuzzlesPage> {
  const month = monthOf(now);
  const puzzles = await Promise.all(
    puzzlesIn(month).map(async (puzzle) => {
      const [shown, teams] = await Promise.all([shownOf(knows, puzzle), ranking(store, contestOf(puzzle, month), me)]);
      const at = teams.findIndex((it) => it.isMine);
      return shown && { ...shown, teams: teams.length, first: teams[0] ?? null, mine: at < 0 ? null : { ...teams[at]!, rank: at + 1 } };
    }),
  );
  return { month, puzzles: puzzles.filter((it) => it !== null) };
}

const ownEntry = ({ team: _, ...it }: Mine): OwnEntry => it;

/** `null` if there is no such puzzle this month. */
export async function puzzlePage(store: Store, knows: Pick<Knows, "file">, slug: string, me: string | null, now = Date.now()): Promise<PuzzlePage | null> {
  const month = monthOf(now);
  const before = monthBefore(month);
  const puzzle = puzzlesIn(month).find((it) => it.slug === slug);
  const shown = puzzle && (await shownOf(knows, puzzle));
  if (!shown) return null;
  const contest = contestOf(puzzle, month);
  const [teams, mine, last, version] = await Promise.all([
    ranking(store, contest, me),
    me === null ? null : mineIn(store, contest, me),
    ranking(store, contestOf(puzzle, before), me),
    playableVersion(store, contest.frozen, contest.map),
  ]);
  return { month, shown, isPlayable: version !== null, teams, mine: mine && ownEntry(mine), before: { month: before, teams: last.slice(0, SHOWN_BEFORE) } };
}
