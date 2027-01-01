// One puzzle fight: the boss, the rules, one's own team, the five runs that everybody plays, and the ranking.

import { useEffect, useMemo, useRef, useState } from "react";
import type { Game } from "../build-editor/numbers";
import { warningsOf } from "../build-editor/rules";
import { lastTeam } from "../build-editor/store";
import type { Team } from "../build-editor/team";
import { wordsOf, wrongWith } from "../contest/rules";
import { candidates } from "../measured/known";
import { shortOf } from "../measured/links";
import { Members } from "../shared/one";
import { SmallMap, type Crowd } from "../site/board";
import type { Outline } from "../site/data";
import { keep, readKept } from "../site/kept";
import { loadOutline } from "../site/load";
import { linkTo, remember } from "../site/now";
import { Portrait, Sign, SkillTile } from "../site/ui";
import { capital } from "../site/words";
import type { Known } from "../team-finder/known";
import { OpenButton } from "../team-finder/open";
import { playsAs, teamsFor } from "../team-finder/teams";
import { useYours } from "../team-finder/yours";
import { useFight, type Fight } from "./fight";
import { keepBest, ownBests } from "./own";
import { packed, SEEDS, type Puzzle } from "./puzzles";
import { Ranking, useRanking } from "./ranking";
import { Result } from "./result";
import { byScore, contestOf, isSolved, scoreOf } from "./season";
import type { PuzzlePage, PuzzleShown } from "./shown";
import { solvedIn } from "./solved";
import { daysLeft, Hard, nameOfMonth, resultOf } from "./words";

/** The team that somebody took last in each puzzle. */
const TEAM = "puzzles.team";
/** What the list calls the team that is open in the build editor. */
const OPEN = "open";

interface Choice {
  key: string;
  name: string;
  team: Team;
}

interface Choices {
  own: Choice[];
  fitting: Choice[];
  others: Choice[];
}

/** Nothing that a puzzle or the game forbids is in the team. */
const isFine = (game: Game, puzzle: Puzzle, team: Team) => wrongWith(game, team, puzzle.rules).length + warningsOf(game, team).wrong.length === 0;

/** One's own teams, and the known ones in the size that may come along. */
function useChoices(known: Known, puzzle: Puzzle, running: { current: unknown }): Choices {
  const { game, presets, experiments } = known;
  const theirs = useMemo(() => {
    const place = game.facts.maps.find((it) => it.id === puzzle.map && !it.farm);
    if (!place) return { fitting: [], others: [] };
    const most = Math.min(place.party ?? 8, ...puzzle.rules.flatMap((it) => (it.is === "heroes" ? [it.most + 1] : [])));
    const all = teamsFor(known, { ...place, party: most }, puzzle.mode).map(({ key, team }): Choice => ({ key, name: shortOf(team.name), team: packed(puzzle, team) }));
    return { fitting: all.filter((it) => isFine(game, puzzle, it.team)), others: all.filter((it) => !isFine(game, puzzle, it.team)) };
  }, []);
  const whole = useMemo(() => candidates(game, presets, experiments, puzzle.map), []);
  const yours = useYours(game, whole, running);
  const own = useMemo(
    () =>
      yours.map(({ team, where }): Choice => ({ key: where === "open" ? OPEN : `saved/${team.name}`, name: where === "open" ? `${team.name}, open in the build editor` : team.name, team: packed(puzzle, team) })),
    [yours],
  );
  return { own, ...theirs };
}

export function OnePuzzle({ puzzle, page, known }: { puzzle: Puzzle; page: PuzzlePage; known: Known }) {
  const { game } = known;
  const { month, shown, isPlayable } = page;
  const contest = useMemo(() => contestOf(puzzle, month), []);
  const running = useRef<unknown>(null);
  const choices = useChoices(known, puzzle, running);
  const [key, setKey] = useState(() => (readKept(TEAM) as Record<string, string> | null)?.[puzzle.slug]);
  const choose = (next: string) => {
    keep(TEAM, { ...(readKept(TEAM) as Record<string, string> | null), [puzzle.slug]: next });
    setKey(next);
  };
  const chosen = useMemo(() => {
    const all = [...choices.own, ...choices.fitting, ...choices.others];
    const open = lastTeam(game.basics);
    return all.find((it) => it.key === key) ?? (key === OPEN ? all.find((it) => open && playsAs(it.team, open)) : undefined) ?? all[0];
  }, [choices, key]);
  const ranking = useRanking(page);
  const [here, setHere] = useState(() => ownBests(month)[puzzle.slug]);
  const fight = useFight(game, contest, (team, runs) => {
    const score = scoreOf(runs);
    setHere(keepBest(month, puzzle.slug, score));
    remember({ tool: "puzzles", title: puzzle.name, note: `${resultOf(score)}, ${team.name}`, link: linkTo("puzzles", puzzle.slug) });
  });
  running.current = fight.isBusy || null;
  useEffect(() => void (document.title = `${puzzle.name} - Puzzle fights - Rust4GW`), []);
  const ours = solvedIn(puzzle.slug);
  const [first] = ranking.teams;
  const entered = ranking.teams.find((it) => it.isMine);
  const [best] = [here, entered && scoreOf(entered.runs)].filter((it) => it !== undefined).sort(byScore);
  return (
    <main className="puzzles one-puzzle">
      <header>
        <div>
          <a className="back" href={linkTo("puzzles", null)}>
            <Sign of="left" size={14} />
            All puzzle fights
          </a>
          <h1>{puzzle.name}</h1>
          <p>{puzzle.about}</p>
        </div>
        <Hard of={puzzle.hard} />
      </header>
      <div className="main">
        {chosen ? (
          <YourTeam game={game} puzzle={puzzle} choices={choices} chosen={chosen} choose={choose} fight={fight} isPlayable={isPlayable} />
        ) : (
          <section className="pane">
            <p className="empty">
              We know no team for this place. Put one together in the <a href={linkTo("build-editor", null)}>build editor</a>.
            </p>
          </section>
        )}
        {(fight.fought || fight.failed) && <Result game={game} puzzle={puzzle} contest={contest.id} fight={fight} ranking={ranking} />}
        <Ranking of={ranking} page={page} />
      </div>
      <aside>
        <Boss puzzle={puzzle} shown={shown} />
        <section className="pane" aria-label="Times">
          <dl className="facts">
            {first && (
              <div>
                <dt>First place</dt>
                <dd>{resultOf(scoreOf(first.runs))}</dd>
              </div>
            )}
            {ours && (
              <div>
                <dt>Our team</dt>
                <dd>{resultOf({ won: SEEDS.length, ...ours })}</dd>
              </div>
            )}
            <div>
              <dt>Your best</dt>
              <dd className={best && isSolved(best) ? "good" : undefined}>{best ? resultOf(best) : "not tried"}</dd>
            </div>
          </dl>
        </section>
        <HowItWorks month={month} />
      </aside>
    </main>
  );
}

interface Own {
  game: Game;
  puzzle: Puzzle;
  choices: Choices;
  chosen: Choice;
  choose: (key: string) => void;
  fight: Fight;
  isPlayable: boolean;
}

function YourTeam({ game, puzzle, choices: { own, fitting, others }, chosen, choose, fight, isPlayable }: Own) {
  const { team } = chosen;
  const broken = puzzle.rules.map((rule) => ({ rule, wrong: wrongWith(game, team, [rule]) }));
  const { wrong } = warningsOf(game, team);
  const isReady = wrong.length === 0 && broken.every((it) => it.wrong.length === 0);
  const line = (it: Choice) => (
    <option key={it.key} value={it.key}>
      {it.name}
    </option>
  );
  return (
    <section className="pane your-team" aria-label="Your team">
      <ul className="rules-of">
        {broken.map(({ rule, wrong }) => (
          <li key={rule.is + wordsOf(rule)} className={wrong.length > 0 ? "is-broken" : undefined}>
            <Sign of={wrong.length > 0 ? "close" : "check"} size={18} />
            <span>
              <b>{wordsOf(rule)}</b>
              {wrong.length > 0 && <small>{`${wrong.slice(0, 3).join(". ")}${wrong.length > 3 ? `, and ${wrong.length - 3} more` : ""}.`}</small>}
            </span>
          </li>
        ))}
      </ul>
      <div className="goes">
        <label className="choose">
          <span>With this team</span>
          <select value={chosen.key} disabled={fight.isBusy} onChange={(event) => choose(event.currentTarget.value)}>
            {own.length > 0 && <optgroup label="Your teams">{own.map(line)}</optgroup>}
            {fitting.length > 0 && <optgroup label="Known teams that keep the rules">{fitting.map(line)}</optgroup>}
            {others.length > 0 && <optgroup label="Known teams that you would have to change">{others.map(line)}</optgroup>}
          </select>
        </label>
        {/* Whoever comes back from the build editor wants to fight with what is open there */}
        <OpenButton game={game} team={{ ...team, name: chosen.key === OPEN || chosen.key.startsWith("saved/") ? team.name : puzzle.name }} text="Change it in the build editor" isMain={!isReady} before={() => choose(OPEN)} />
      </div>
      <Members game={game} members={team.members} />
      {wrong.length > 0 && (
        <ul className="wrong-with">
          {wrong.map((it) => (
            <li key={it} className="wrong">
              {it}
            </li>
          ))}
        </ul>
      )}
      <div className="fight-with">
        {fight.isBusy ? (
          <button type="button" onClick={fight.stop}>
            Stop
          </button>
        ) : (
          <button type="button" className="act" disabled={!isReady || !isPlayable} onClick={() => fight.start(team)}>
            <Sign of="swords" size={16} />
            Fight {puzzle.boss}
          </button>
        )}
        <span className="quiet">
          {!isPlayable ? "The simulation of this month is not ready yet. Try again in a minute." : isReady ? `${SEEDS.length} runs, always with the same luck. Your computer plays them.` : "Your team has to keep all rules first."}
        </span>
      </div>
    </section>
  );
}

function Boss({ puzzle, shown: { boss, map, at, foes } }: { puzzle: Puzzle; shown: PuzzleShown }) {
  const [ground, setGround] = useState<Outline | null>(null);
  useEffect(() => void (map.hasGround && loadOutline(map.id).then(setGround, console.error)), []);
  const crowds = useMemo<Crowd[]>(() => [{ at: foes }, { at: [at], kind: "gold", boss: true }], []);
  return (
    <section className="pane boss" aria-label="The boss">
      <div className="name-of-boss">
        <Portrait file={boss.picture} sign="skull" of={boss.profession} />
        <span>
          <h2>
            <a href={linkTo("foes", boss.slug)}>{puzzle.boss}</a>
          </h2>
          <small>{[boss.profession && capital(boss.profession), boss.level && `level ${boss.level}`].filter(Boolean).join(", ")}</small>
          <small>{`${map.name}, ${puzzle.mode} mode`}</small>
        </span>
      </div>
      <div className="skills-of-boss">
        {boss.skills.map((it) => (
          <SkillTile key={it.name} {...it} title={it.name} />
        ))}
      </div>
      {map.hasGround && (
        <div className="ground-of-boss">
          {ground && <SmallMap map={map.id} ground={ground} crowds={crowds} label={map.name} href={linkTo("map-viewer", null, { map: map.slug, mode: puzzle.mode })} />}
        </div>
      )}
    </section>
  );
}

function HowItWorks({ month }: { month: string }) {
  const [now] = useState(Date.now);
  return (
    <section className="pane how-it-works" aria-label="How it works">
      <div className="head">
        <h2>How it works</h2>
      </div>
      <ul>
        <li>Your team goes straight to the boss. The time stops when the boss is dead.</li>
        <li>Once the whole party is dead, the run is lost. There is no second try in it.</li>
        <li>Everybody plays the same five runs with the same luck. Who wins more of them is better, then who is faster on average, and then who has fewer deaths.</li>
        <li>Our server plays the runs of everybody in the ranking again, so nobody can invent a result.</li>
        <li>Others see your name, the professions and the times. Your skills stay your secret.</li>
        <li>{`The ranking of ${nameOfMonth(month)} ends in ${daysLeft(month, now)}, and a new one begins.`}</li>
      </ul>
    </section>
  );
}
