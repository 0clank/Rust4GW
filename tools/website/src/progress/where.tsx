// "Where next?": of what is left, the places that the own team clears most easily.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Mode, Team } from "../build-editor/team";
import { lastTeam } from "../build-editor/store";
import { rewardFor, tenths } from "../leaderboard/words";
import { candidates } from "../measured/known";
import { shortOf } from "../measured/links";
import { Classes } from "../measured/maps";
import type { Result } from "../measured/results";
import { Dots, StillMap } from "../site/board";
import type { Outline } from "../site/data";
import { keep, readKept } from "../site/kept";
import { loadGroups, loadOutline } from "../site/load";
import { LoadingPart } from "../site/loading";
import { linkTo } from "../site/now";
import type { useOwned } from "../site/owned";
import { Sign } from "../site/ui";
import { clock, count } from "../site/words";
import { buildAt } from "../team-finder/build";
import { fit, isFitting } from "../team-finder/fit";
import type { Have } from "../team-finder/have";
import type { Known } from "../team-finder/known";
import { OpenButton } from "../team-finder/open";
import { playsAs, waysToPlay } from "../team-finder/teams";
import { useYours } from "../team-finder/yours";
import type { Goal } from "./goals";
import { resultIn, type Goes } from "./next";
import { useNext, useSpots, type Next, type Option } from "./play";

export type What = "vanquish" | "mission" | "hard mission";
const NAMES: Record<What, string> = { vanquish: "Vanquish", mission: "Mission", "hard mission": "Hard mission" };
const WHATS = Object.keys(NAMES) as What[];
const modeOf = (what: What): Mode => (what === "mission" ? "normal" : "hard");

/** The team that somebody took last. */
const TEAM = "progress.team";
/** So many places are shown at first. */
const FIRST = 8;

interface Props {
  known: Known;
  what: What;
  choose: (what: What) => void;
  goals: Goal[];
  done: ReadonlySet<string>;
  tick: ReturnType<typeof useOwned>[1];
  have: Have;
  mine: ReadonlySet<string>;
}

export function WhereNext(props: Props) {
  const { known, what, choose, goals } = props;
  const { loaded, partly, unknown, failed } = useSpots(known, goals, modeOf(what), what === "vanquish" ? "maps" : "missions");
  return (
    <section className="pane where-next" aria-label="Where next?">
      <div className="head">
        <h2>Where next?</h2>
      </div>
      <div className="toggles">
        {WHATS.map((it) => (
          <button key={it} type="button" aria-pressed={it === what} onClick={() => choose(it)}>
            {NAMES[it]}
          </button>
        ))}
      </div>
      {failed ? <p className="empty wrong">The results could not be loaded. {failed}</p> : loaded ? <WithTeam key={what} {...props} loaded={loaded} /> : <LoadingPart what="Loading what teams did there" />}
      <LeftOut what={what} partly={partly.filter((it) => !props.done.has(it.slug))} unknown={unknown.filter((it) => !props.done.has(it.slug))} />
    </section>
  );
}

/** Places that nobody can compare yet. */
function LeftOut({ what, partly, unknown }: { what: What; partly: Goal[]; unknown: Goal[] }) {
  if (partly.length + unknown.length === 0) return null;
  const kind = (goals: Goal[]) => count(goals.length, what === "vanquish" ? "vanquish" : "mission", what === "vanquish" ? "vanquishes" : "missions");
  return (
    <p className="note">
      {unknown.length > 0 && `${kind(unknown)} that you have left ${unknown.length === 1 ? "is" : "are"} not compared, because nobody has recorded the foes there yet. `}
      {partly.length > 0 && `Only a part of ${partly.map((it) => it.name).join(" and ")} is recorded. `}
      <a href="/recordings">Send in a recording</a>
    </p>
  );
}

/** A team of the build editor or a known one, as the list of teams has it. */
interface Choice {
  key: string;
  name: string;
  goes: Goes;
  team: Team;
}

function WithTeam({ known, what, goals, done, tick, have, mine, loaded }: Props & { loaded: NonNullable<ReturnType<typeof useSpots>["loaded"]> }) {
  const { game, presets, experiments } = known;
  const about = useMemo(() => {
    const players = waysToPlay(known);
    return { known, have, mine, players, build: buildAt(game, have.build, players) };
  }, [have, mine]);
  const all = useMemo(() => candidates(game, presets, experiments, 0), []);
  const busy = useRef<unknown>(null);
  const yours = useYours(game, all, busy);
  const choices = useMemo(() => {
    const own = yours.map((it): Choice => ({ key: it.where === "open" ? "open" : `saved/${it.team.name}`, name: it.where === "open" ? `${it.team.name}, open in the build editor` : it.team.name, goes: { yours: it }, team: it.team }));
    const rank = new Map(loaded.best.map((key, at) => [key, at]));
    const theirs = all.flatMap((it): Choice[] => {
      const fitting = fit(game, it, have, mine, about.players, about.build);
      return isFitting(fitting) ? [{ key: `known/${it.key}`, name: shortOf(it.team.name), goes: { known: it.key }, team: fitting.team }] : [];
    });
    const placeOf = ({ goes }: Choice) => ("known" in goes ? (rank.get(goes.known) ?? all.length) : 0);
    return { own, theirs: theirs.sort((a, b) => placeOf(a) - placeOf(b)) };
  }, [yours, about, loaded]);

  const [key, setKey] = useState(() => readKept(TEAM));
  const chosen = useMemo(() => {
    const every = [...choices.own, ...choices.theirs];
    const open = lastTeam(game.basics);
    return every.find((it) => it.key === key) ?? every.find((it) => open && playsAs(it.team, open)) ?? every[0];
  }, [choices, key]);
  if (!chosen) return <p className="empty">No known team goes with the heroes and classes that you have. Put one together in the build editor.</p>;
  const pick = (key: string) => {
    keep(TEAM, key);
    setKey(key);
  };
  const line = (it: Choice) => (
    <option key={it.key} value={it.key}>
      {it.name}
    </option>
  );
  return (
    <>
      <div className="goes">
        <label className="choose">
          <span>With this team</span>
          <select value={chosen.key} onChange={(event) => pick(event.currentTarget.value)}>
            {choices.own.length > 0 && <optgroup label="Your teams">{choices.own.map(line)}</optgroup>}
            <optgroup label="Known teams, the best first">{choices.theirs.map(line)}</optgroup>
          </select>
        </label>
        <Classes of={chosen.team.members.map((it) => it.profession)} />
        {choices.own.length === 0 && (
          <small>
            Save your own team in the <a href={linkTo("build-editor", null)}>build editor</a>, and you can take it here.
          </small>
        )}
      </div>
      <Places known={known} what={what} goals={goals} done={done} tick={tick} loaded={loaded} about={about} goes={chosen.goes} busy={busy} />
    </>
  );
}

function Places(props: Pick<Props, "known" | "what" | "goals" | "done" | "tick"> & {
  loaded: Parameters<typeof useNext>[0];
  about: Parameters<typeof useNext>[1];
  goes: Goes;
  busy: { current: unknown };
}) {
  const { known, what, goals, done, tick, loaded, about, goes, busy } = props;
  const left = useMemo(() => new Set(goals.filter((it) => !done.has(it.slug)).map((it) => it.slug)), [goals, done]);
  const next = useNext(loaded, about, goes, left);
  busy.current = next.doing;
  const [isAll, showAll] = useState(false);
  const [first, ...others] = next.options.filter((it) => it.entry);
  const out = next.options.filter((it) => !it.entry);
  const isTried = first !== undefined && resultIn(first) !== null;
  if (next.options.length === 0) {
    return <p className="empty">{left.size === 0 ? "You have done all of them!" : "You have done all that the simulation can play so far."}</p>;
  }
  const shown = isAll ? others : others.slice(0, FIRST);
  const check = (it: Option) => (
    <label className="check" title="I have done it">
      <input type="checkbox" aria-label={`I have done ${it.spot.goal.name}`} checked={false} onChange={() => tick(it.spot.goal.slug, true)} />
    </label>
  );
  return (
    <>
      <Progress next={next} isTried={isTried} />
      {first && <First key={`${first.spot.goal.slug} ${what}`} option={first} known={known} what={what} isTried={isTried} check={check(first)} />}
      {shown.length > 0 && (
        <ol className="places" start={2}>
          {shown.map((it, at) => (
            <li key={it.spot.goal.slug}>
              <i>{at + 2}</i>
              <a href={linkOf(it, what)}>
                <b>{it.spot.goal.name}</b>
                <small>{told(it, what)}</small>
              </a>
              {check(it)}
            </li>
          ))}
        </ol>
      )}
      {others.length > FIRST && (
        <button type="button" className="plain more" onClick={() => showAll(!isAll)}>
          {isAll ? "Show only the first ones" : `Show the other ${others.length - FIRST}`}
        </button>
      )}
      {out.length > 0 && <p className="note">{`This team cannot go to ${out.map((it) => it.spot.goal.name).join(", ")}: ${out[0]!.why}.`}</p>}
    </>
  );
}

function Progress({ next: { doing, failed, toPlay, play, stop }, isTried }: { next: Next; isTried: boolean }) {
  return (
    <div className="tries">
      {doing ? (
        <div className="doing" role="status">
          <span>
            {`${doing.done} of about ${count(Math.max(doing.of, doing.done), "run")} played`}
            {doing.at.length > 0 && <small>Now in {doing.at.join(" and ")}</small>}
          </span>
          <button type="button" onClick={stop}>
            Stop
          </button>
          <span className="bar" style={{ "--part": `${Math.min(100, (100 * doing.done) / Math.max(1, doing.of))}%` }} />
        </div>
      ) : (
        toPlay > 0 && (
          <>
            <button type="button" className="act" onClick={play}>
              <Sign of="play" size={14} />
              {isTried ? "Play more runs to be surer" : "Let this team try them"}
            </button>
            <small>{`About ${count(toPlay, "run")} in the simulation, on your device. That takes a few minutes, and longer on a phone.`}</small>
          </>
        )
      )}
      {failed && <p className="wrong">{failed}</p>}
    </div>
  );
}

/** The guide of a map, and the steps of a mission. */
const linkOf = ({ spot: { goal }, entry }: Option, what: What) => (what === "vanquish" ? linkTo("vanquish-guide", goal.map.slug, { team: entry?.key }) : linkTo("campaign", goal.step ?? goal.slug));

const wins = (what: What) => (what === "vanquish" ? "clears it" : "wins it");
const deathsOf = ({ deaths }: Result) => (deaths < 0.05 ? "no deaths" : `${tenths(deaths)} deaths a run`);

/** What the team did there, or what one can expect. */
function told(option: Option, what: What): string {
  const own = resultIn(option);
  if (own) return [`${own.cleared} of ${count(own.runs, "run")}`, deathsOf(own), ...(own.seconds ? [clock(own.seconds)] : [])].join(", ");
  const { before, isOfOthers } = option;
  if (before.runs === 0) return "Nobody has tried it yet";
  const share = `${Math.round((100 * before.cleared) / before.runs)}%`;
  return isOfOthers ? `Not tried yet. All known teams together: ${share}` : `Not tried yet. With another build for you it ${wins(what)} in ${share}`;
}

/** The place where to go next, with its ground. */
function First({ option, known, what, isTried, check }: { option: Option; known: Known; what: What; isTried: boolean; check: ReactNode }) {
  const { spot, entry } = option;
  const { goal, place, mode } = spot;
  const result = resultIn(option);
  const rewards = place.modes[mode].rewards;
  const reward = rewards && result?.seconds ? rewardFor(rewards, result.seconds) : null;
  const heroes = new Map(known.game.facts.heroes.map((it) => [it.id, it.name]));
  const { members } = entry!.team;
  const isSmaller = members.length < 8 && entry!.name.endsWith(`, for ${members.length}`);
  return (
    <div className="first-place">
      <Ground goal={goal} />
      <div className="name-of-place">
        <span>
          <small>{isTried ? "Go here next" : "Probably the easiest"}</small>
          <h3>{goal.name}</h3>
          <small>{goal.region}</small>
        </span>
        {check}
      </div>
      <p>
        {result ? (
          <>
            Your team <b>{`${wins(what)} in ${result.cleared} of ${count(result.runs, "run")}`}</b>
            {`, with ${deathsOf(result)}`}
            {result.seconds ? ` and in about ${clock(result.seconds)}` : ""}
            {reward && `. That is the ${reward.charAt(0).toLowerCase()}${reward.slice(1)}`}.
          </>
        ) : (
          `${told(option, what)}.`
        )}
      </p>
      {isSmaller && <p className="quiet">{`Only ${members.length} can go there: ${members.map((it) => (it.hero === null ? "you" : (heroes.get(it.hero) ?? it.name))).join(", ")}.`}</p>}
      <div className="buttons-of-place">
        <a className="button is-main" href={linkOf(option, what)}>
          {what === "vanquish" ? "Vanquish guide" : "Step by step"}
        </a>
        <OpenButton game={known.game} team={entry!.team} text="Open the team" isMain={false} />
        <a className="button" href={linkTo("map-viewer", null, { map: goal.map.slug, mode })}>
          Map
        </a>
      </div>
    </div>
  );
}

function Ground({ goal: { map } }: { goal: Goal }) {
  const [shown, setShown] = useState<{ ground: Outline; foes: [number, number][] } | null>(null);
  useEffect(() => {
    let isGone = false;
    const read = async () => {
      const [ground, groups] = await Promise.all([loadOutline(map.id), loadGroups(map.id).catch(() => [])]);
      if (!isGone) setShown({ ground, foes: groups.map(({ x, y }) => [x, y]) });
    };
    read().catch(console.error);
    return () => {
      isGone = true;
    };
  }, []);
  return (
    <a className="ground-of-place" href={linkTo("map-viewer", null, { map: map.slug, mode: "hard" })} aria-label={`Open ${map.name} in the map viewer`}>
      {shown && (
        <StillMap ground={shown.ground}>
          <Dots at={shown.foes} />
        </StillMap>
      )}
    </a>
  );
}
