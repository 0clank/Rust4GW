// Looks for a team that solves a puzzle fight, and keeps the best one in scripts/puzzles/solutions.json.
//
//   npm run puzzles -- --search no-elites     for a minute, and goes on from the one that is there
//   npm run puzzles -- --search no-elites 5   for five minutes

import { execFile } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { programIn } from "../../server/simulate";
import type { Experiments } from "../../src/build-editor/experiments";
import experiments from "../../src/build-editor/experiments.json";
import type { Game } from "../../src/build-editor/numbers";
import type { Presets } from "../../src/build-editor/presets";
import presets from "../../src/build-editor/presets.json";
import { mistakes } from "../../src/build-editor/rules";
import type { Line, Run } from "../../src/build-editor/runs";
import { newTeam, type Member, type Team } from "../../src/build-editor/team";
import { wrongWith } from "../../src/contest/rules";
import type { Outcome } from "../../src/leaderboard/leaderboard";
import { candidates, playerBuilds } from "../../src/measured/known";
import { SEEDS, type Puzzle } from "../../src/puzzles/puzzles";
import { isSolved, outcomeOf, scoreOf } from "../../src/puzzles/season";
import { fightOf } from "./fights";

const MOST_BYTES = 200_000_000;

/** What the ranking has of each run: src/puzzles/season.ts */
export type Played = Outcome[];
/** The lower the better. Somebody who wins more is always better. */
const worth = (runs: Played) => {
  const { won, seconds, deaths } = scoreOf(runs);
  return (runs.length - won) * 1_000 + seconds + deaths;
};

/** Runs with other luck. Without them the search would end with a team that was only lucky, and that loses after the next change of the simulation. */
const OTHERS = { runs: 20, seed: 201 };
/** Among a hundred teams one always wins 20 runs only by luck, so a better one has to show it in these too. */
const AGAIN = { runs: 40, seed: 221 };
/** Seconds that a team may be slower to lose one percent less of them. */
const FOR_A_PERCENT = 15;

/** Plays so many runs, the first one with this seed. */
export async function playPuzzle(home: string, game: Game, puzzle: Puzzle, team: Team, runs = SEEDS.length, seed = SEEDS[0]!): Promise<Played> {
  const folder = mkdtempSync(join(tmpdir(), "puzzle-"));
  try {
    const [party, bot] = [join(folder, "party.json"), join(folder, "bot.json")];
    const fight = fightOf(game, puzzle, team);
    writeFileSync(party, JSON.stringify(fight.party));
    if (fight.bot) writeFileSync(bot, JSON.stringify(fight.bot));
    const orders = ["simulate", String(fight.map), "--runs", String(runs), "--seed", String(seed), "--party", party, "--json", ...(fight.bot ? ["--bot", bot] : []), ...(fight.mode === "normal" ? ["--normal"] : [])];
    const { stdout } = await promisify(execFile)(programIn(home), orders, { cwd: home, maxBuffer: MOST_BYTES });
    const lines = stdout.split("\n").filter((it) => it.startsWith('{"')).map((it) => JSON.parse(it) as Line);
    const all = lines.filter((it): it is Run => it.is === "run").sort((a, b) => a.seed - b.seed);
    return all.map((it) => outcomeOf(puzzle, it));
  } finally {
    rmSync(folder, { recursive: true });
  }
}

const anyOf = <T>(all: readonly T[]): T => all[Math.floor(Math.random() * all.length)]!;
const chance = (part: number) => Math.random() < part;

/** Everything that known teams and builds play. */
function pools(game: Game, map: number) {
  const teams = candidates(game, presets as unknown as Presets, experiments as unknown as Experiments, map).map((it) => it.team);
  const players = playerBuilds(game, presets as unknown as Presets, experiments as unknown as Experiments).map((it) => it.member);
  const isForHero = ({ skills }: Member) => skills.every((id) => !game.skills.get(id)?.pveOnly);
  const heroes = [...teams.flatMap((it) => it.members.slice(1)), ...players.filter(isForHero).map((it) => ({ ...it, otherSets: [] }))];
  const skills = [...new Set([...heroes, ...players].flatMap((it) => it.skills))].flatMap((id) => game.skills.get(id) ?? []);
  return { teams, players, heroes, skills };
}

/** With a hero for everybody who has the right profession, and a mercenary where nobody is left. */
function named(game: Game, members: Member[]): Member[] {
  const taken = new Set<number>();
  return members.map((member, at) => {
    if (at === 0) return { ...member, hero: null, name: "You" };
    const free = game.facts.heroes.filter((it) => !taken.has(it.id));
    const hero = free.find((it) => it.profession === member.profession) ?? free.find((it) => it.profession === null)!;
    taken.add(hero.id);
    return { ...member, hero: hero.id, name: hero.name };
  });
}

export async function search(home: string, game: Game, puzzle: Puzzle, before: Team | null, minutes: number): Promise<{ team: Team; played: Played } | null> {
  const { teams, players, heroes, skills } = pools(game, puzzle.map);
  const most = Math.min(game.facts.maps.find((it) => it.id === puzzle.map && !it.farm)?.party ?? 8, 8);
  const { rules } = puzzle;
  const mostHeroes = Math.min(most - 1, ...rules.flatMap((it) => (it.is === "heroes" ? [it.most] : [])));
  const mostSkills = Math.min(8, ...rules.flatMap((it) => (it.is === "skills" ? [it.most] : [])));
  const noElites = rules.some((it) => it.is === "no_elites");
  const once = rules.some((it) => it.is === "each_skill_once");
  const made = (members: Member[]): Team => ({ ...newTeam(game.basics), name: puzzle.name, map: puzzle.map, mode: puzzle.mode, members: named(game, members) });
  const isAllowed = (team: Team) => wrongWith(game, team, rules).length === 0 && team.members.every((it) => mistakes(game, it).length === 0);

  /** Without the skills that the rules forbid. */
  const trimmed = (member: Member, used = new Set<number>()): Member => {
    const fine = member.skills.map((id) => (id !== 0 && ((noElites && game.skills.get(id)?.elite) || (once && used.has(id))) ? 0 : id));
    for (let many = fine.filter(Boolean).length; many > mostSkills; many--) fine[anyOf(fine.flatMap((id, at) => (id ? [at] : [])))] = 0;
    return { ...member, skills: fine };
  };
  const fits = (member: Member) => wrongWith(game, made([member]), rules.filter((it) => it.is === "without" || it.is === "only")).length === 0;
  const own = { players: players.filter(fits), heroes: heroes.filter(fits) };
  if (own.players.length === 0) own.players = own.heroes;
  const allDifferent = rules.some((it) => it.is === "all_different");
  const arranged = (members: Member[]): Member[] => {
    const used = new Set<number>();
    return members.map((it) => {
      const member = trimmed(it, used);
      if (once) member.skills.forEach((id) => used.add(id));
      return member;
    });
  };
  const fillUp = (members: Member[]): Member[] => {
    const all = [...members];
    while (all.length < mostHeroes + 1) {
      const free = allDifferent ? own.heroes.filter((it) => !all.some((other) => other.profession === it.profession)) : own.heroes;
      if (free.length === 0) break;
      all.push(anyOf(free));
    }
    return all;
  };
  const begin = (): Team => {
    const [you, ...others] = anyOf(teams).members;
    const player = chance(0.5) && fits(you!) ? you! : anyOf(own.players);
    const kept = others.filter(fits).sort(() => Math.random() - 0.5);
    const different = allDifferent ? kept.filter((it, at) => it.profession !== player.profession && kept.findIndex((one) => one.profession === it.profession) === at) : kept;
    return made(arranged(fillUp([player, ...different.slice(0, mostHeroes)])));
  };
  const changed = (team: Team): Team => {
    const members = [...team.members];
    const at = Math.floor(Math.random() * members.length);
    const member = members[at]!;
    if (chance(0.35)) members[at] = at === 0 ? anyOf(own.players) : anyOf(own.heroes);
    else {
      const slots = [...member.skills];
      const filled = slots.filter(Boolean).length;
      const slot = filled >= mostSkills ? anyOf(slots.flatMap((id, place) => (id ? [place] : []))) : Math.floor(Math.random() * slots.length);
      const isUsable = (it: (typeof skills)[number]) =>
        (it.profession === null || it.profession === member.profession || it.profession === member.secondary) && (it.attribute === null || it.attribute in member.points || chance(0.1)) && !slots.includes(it.id);
      const possible = skills.filter(isUsable);
      if (possible.length > 0) slots[slot] = anyOf(possible).id;
      members[at] = { ...member, skills: slots };
    }
    return made(arranged(members));
  };

  const until = Date.now() + minutes * 60_000;
  let tried = 0;
  let best: { team: Team; played: Played; worth: number } | null = null;
  /** Keeps it if it is better. One that is worse already without the other runs is not worth their time. */
  const attempt = async (team: Team) => {
    const played = await playPuzzle(home, game, puzzle, team);
    if (best && worth(played) >= best.worth) return;
    const others: Played = [];
    let [lost, all] = [0, 0];
    for (const { runs, seed } of [OTHERS, AGAIN]) {
      others.push(...(await playPuzzle(home, game, puzzle, team, runs, seed)));
      lost = others.length - scoreOf(others).won;
      all = worth(played) + (lost / others.length) * 100 * FOR_A_PERCENT;
      if (best && all >= best.worth) return;
    }
    best = { team, played, worth: all };
    const { won, seconds, deaths } = scoreOf(played);
    console.log(
      `${puzzle.slug}, team ${tried}: ${won} of ${played.length} won, ${seconds.toFixed(1)} s, ${deaths} deaths, and ${lost} of ${others.length} others lost: ` +
        team.members.map((it) => `${it.profession}/${it.secondary}`).join(", "),
    );
  };
  if (before && isAllowed(before)) await attempt(before);
  const worker = async () => {
    while (Date.now() < until) {
      const share = 1 - (until - Date.now()) / (minutes * 60_000);
      const team = !best || (!isSolved(scoreOf(best.played)) && chance(0.5)) || chance(0.25 * (1 - share)) ? begin() : changed(chance(0.3) ? changed(best.team) : best.team);
      if (!isAllowed(team)) continue;
      tried++;
      await attempt(team);
    }
  };
  // Each program plays its runs at the same time by itself
  await Promise.all(Array.from({ length: Math.max(1, Math.ceil(availableParallelism() / 2)) }, worker));
  return best;
}
