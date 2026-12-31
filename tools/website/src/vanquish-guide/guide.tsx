// Lets the own team play on a map, and tells what is dangerous for it there and what helps.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { GameMap } from "../build-editor/facts";
import { lastTeam } from "../build-editor/store";
import { capturesOf } from "../database/captures";
import { Line, useOutline } from "../database/details";
import { canCapture, foeRows } from "../database/model";
import { useAlong } from "../flight/along";
import type { Stop } from "../flight/flight";
import { HeatBox } from "../heat/box";
import { Heat, heatOf, type What } from "../heat/heat";
import { paintOf } from "../heat/paint";
import { mostOn } from "../measured/known";
import { shortOf } from "../measured/links";
import { Classes, minutes, NotRecorded } from "../measured/maps";
import { isMeasured, loadMeasured, type MeasuredMap, type MeasuredTeam } from "../measured/measured";
import type { Kept } from "../measured/sums";
import { Bar } from "../site/bar";
import { Board, type Point } from "../site/board";
import type { Files, MapOf } from "../site/data";
import { linkTo, nameOfMap, readNow, remember, setAddress, setNow } from "../site/now";
import { readOwned } from "../site/owned";
import { Sign, SkillTile, Tabs, useNarrow } from "../site/ui";
import { amount, capital, clock, count } from "../site/words";
import type { LeftOut } from "../team-finder/fit";
import { EVERYTHING, readHave } from "../team-finder/have";
import type { Known } from "../team-finder/known";
import { OpenButton } from "../team-finder/open";
import { totalOf, type Entry } from "../team-finder/search";
import { entriesOf, playsAs, teamsFor } from "../team-finder/teams";
import { useYours } from "../team-finder/yours";
import { adviceOf, namesOf, type Kinds } from "./advice";
import { RUNS, useGuide, type Doing, type Guide as MadeGuide } from "./play";
import { keepChoice, keptGuides, lastChoice } from "./store";

type GuideFiles = Pick<Files, "maps" | "foes" | "runs">;

/** Skills of each danger. */
const SKILLS = 3;

/** Maps to vanquish. A mission has no guide, because there it is not about killing all foes. */
const placesIn = ({ game }: Known) => game.facts.maps.filter((it) => !it.isMission && !it.farm && it.modes.hard.foes.length > 0);

export function Guide({ files, known, slug }: { files: GuideFiles; known: Known; slug: string }) {
  const map = files.maps.maps.find((it) => it.slug === slug) ?? null;
  const places = useMemo(() => new Map(placesIn(known).map((it) => [it.id, it])), []);
  const place = map && places.get(map.id);
  useEffect(() => {
    // The map of the bar, so that the guide is there with one click
    const now = files.maps.maps.find((it) => it.slug === readNow().map);
    if (slug === "" && now && places.has(now.id)) location.replace(linkTo("vanquish-guide", now.slug));
    if (map) setNow({ map: map.slug, mode: "hard" });
  }, []);
  return (
    <>
      <Bar at="vanquish-guide" choose={(it) => it?.slug !== slug && location.assign(linkTo("vanquish-guide", it?.slug ?? null))} />
      {map && place ? <OfMap files={files} known={known} map={map} place={place} /> : <AllMaps maps={files.maps.maps.filter((it) => places.has(it.id))} wanted={map} />}
    </>
  );
}

/** What one can read about. `wanted` is a map that cannot be played yet. */
function AllMaps({ maps, wanted }: { maps: MapOf[]; wanted: MapOf | null }) {
  const [guides] = useState(keptGuides);
  const rows = [...maps].sort((a, b) => (a.region ?? "").localeCompare(b.region ?? "") || a.name.localeCompare(b.name));
  return (
    <main className="all-maps">
      <h1>Vanquish guide</h1>
      <p className="quiet">
        {wanted && <NotRecorded map={wanted} />}
        Choose a map and a team. It plays there on your own device, and the guide tells what was dangerous for it.
      </p>
      <section className="pane list" aria-label="Maps">
        <ul>
          {rows.map((map) => {
            const [team] = guides.find((it) => it.map === map.slug)?.sum.teams ?? [];
            return (
              <li key={map.id}>
                <a href={linkTo("vanquish-guide", map.slug)}>
                  <span>
                    <b>{nameOfMap(map)}</b>
                    <small>{map.region}</small>
                  </span>
                  {team ? <Classes of={team.classes} /> : <span />}
                  <i>{team && `${team.cleared} of ${team.runs}`}</i>
                  <small className="runs">{team?.seconds ? minutes(team.seconds) : ""}</small>
                </a>
              </li>
            );
          })}
        </ul>
      </section>
    </main>
  );
}

type Tab = "team" | "dangers" | "elites";

function OfMap({ files, known, map, place }: { files: GuideFiles; known: Known; map: MapOf; place: GameMap }) {
  const { game } = known;
  const isNarrow = useNarrow();

  // The team: one of the build editor, or a known one
  const candidates = useMemo(() => teamsFor(known, place, "hard"), []);
  const busy = useRef<unknown>(null);
  const yours = useYours(game, candidates, busy);
  const { entries, leftOut } = useMemo(
    () => entriesOf(known, candidates, [], { have: EVERYTHING, mine: new Set(), measured: null, played: {}, build: null, yours, place, mode: "hard" }),
    [yours],
  );
  const [key, setKey] = useState(() => new URLSearchParams(location.search).get("team") ?? lastChoice());
  // The one that is open in the build editor may be a known one
  const [open] = useState(() => lastTeam(game.basics));
  const chosen = entries.find((it) => it.key === key) ?? entries.find((it) => it.yours === "open") ?? entries.find((it) => open && playsAs(it.team, open)) ?? entries[0]!;
  const [isChoosing, setChoosing] = useState(false);
  const [about] = useState(() => ({ have: readHave(""), mine: readOwned("elites") }));
  const { guide, play, readRuns, tryBetter, stop } = useGuide(known, map, place, chosen, candidates, about);
  busy.current = guide.doing;
  const { sum } = guide;
  const [tab, setTab] = useState<Tab>(sum ? "dangers" : "team");
  useEffect(() => setAddress({ team: chosen.key }), [chosen.key]);
  useEffect(() => void (document.title = `${map.name} - Vanquish guide - Rust4GW`), []);
  const pick = (key: string) => {
    setKey(key);
    keepChoice(key);
    setChoosing(false);
  };
  const begin = () => {
    setTab("dangers");
    void play().then(() => remember({ tool: "vanquish-guide", title: nameOfMap(map), note: `guide for ${shortOf(chosen.name)}`, link: linkTo("vanquish-guide", map.slug, { team: chosen.key }) }));
  };

  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const bosses = useMemo(
    () =>
      foeRows({ ...files.foes, foes: files.foes.foes.filter((it) => it.boss) }, maps, "hard")
        .filter((row) => canCapture(row) && capturesOf(row, maps, true).some((it) => it.map === map))
        .flatMap(({ foe, elites }) => elites.map((skill) => ({ foe, skill }))),
    [],
  );
  const recorded = files.runs.runs.filter((it) => it.map === map.id);
  const inGame = recorded.reduce((sum, it) => sum + it.seconds, 0) / recorded.length;

  const [danger, chooseDanger] = useState<number | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const showDanger = (at: number) => {
    chooseDanger(at);
    list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  };
  const [hot, showHot] = useState<What | null>(null);
  useEffect(() => {
    if (hot && sum && !guide.runs) void readRuns();
  }, [hot, sum, guide.runs]);
  const heat = sum && { what: hot, runs: guide.runs, choose: showHot };
  const board = <DangerMap map={map} dangers={sum?.dangers ?? []} way={sum?.way ?? []} chosen={danger} pick={showDanger} heat={heat} />;
  const progress = <Progress guide={guide} stop={stop} />;
  const playButton = (
    <button type="button" className={sum ? "" : "act"} onClick={begin}>
      <Sign of="play" size={14} />
      {sum ? `${RUNS} more runs` : `Play ${RUNS} runs`}
    </button>
  );
  const dangers = (
    <>
      {place.onlyPart && <p className="note">{`Only a part of this map is recorded: ${place.onlyPart}. So nobody can clear it in the simulation, and these are only the dangers of that part.`}</p>}
      {sum && guide.stranded > 0 && <p className="note bad">{`In ${guide.stranded} of ${count(sum.runs, "run")} you died, and none of the heroes who were still alive can resurrect. That ends the run, so give more of them a skill for it.`}</p>}
      {sum ? (
        <Dangers files={files} dangers={sum.dangers} list={list} chosen={danger} choose={chooseDanger} />
      ) : (
        <div className="no-guide">
          <p>
            <b>{guide.doing ? "The first run is on its way." : "This guide is made of your own team."}</b>
          </p>
          {!guide.doing && <p>It plays {RUNS} runs on your device, and then you see what hurt it, where, and what helps against that. That takes a few minutes, and longer on a phone.</p>}
          {!guide.doing && playButton}
        </div>
      )}
    </>
  );
  const team = (
    <Pane
      title="Your team"
      more={
        <button type="button" className="plain" onClick={() => setChoosing(true)}>
          Change
        </button>
      }
    >
      <button type="button" className="own-team" title="Take another team" onClick={() => setChoosing(true)}>
        <b>{shortOf(chosen.name)}</b>
        <Classes of={chosen.team.members.map((it) => it.profession)} />
      </button>
      {sum && <Figures team={sum.teams[0]!} />}
      {recorded.length > 0 && <p className="in-game">{`${minutes(inGame)} in the game, ${recorded.length === 1 ? "recorded once" : `on average of ${recorded.length} recorded runs`}`}</p>}
      <div className="team-buttons">
        {!guide.doing && playButton}
        <OpenButton game={game} team={chosen.team} text="Open in the build editor" isMain={false} />
      </div>
    </Pane>
  );
  const helps = sum && !place.onlyPart && (
    <Pane title="What would help">
      <Better guide={guide} start={() => void tryBetter()} game={known.game} />
    </Pane>
  );
  const elites = bosses.length > 0 && (
    <Pane title="Elites here" more={<small>{count(new Set(bosses.map((it) => it.foe)).size, "boss", "bosses")}</small>}>
      <ul className="links">
        {bosses.map((it) => (
          <Line key={`${it.foe.slug} ${it.skill.name}`} href={linkTo("foes", it.foe.slug)} picture={<SkillTile {...it.skill} />} name={it.foe.name} about={it.skill.name} />
        ))}
      </ul>
    </Pane>
  );
  const chooser = <ChooseTeam entries={entries} leftOut={leftOut} chosen={chosen} pick={pick} close={() => setChoosing(false)} />;

  if (isNarrow) {
    if (isChoosing) return <main className="guide is-narrow">{chooser}</main>;
    return (
      <main className="guide is-narrow">
        {tab === "dangers" ? (
          <div className="scrolls">
            <div className="map-part">{board}</div>
            {progress}
            {sum && <Figures team={sum.teams[0]!} />}
            {dangers}
          </div>
        ) : (
          <div className="scrolls">
            {tab === "team" && progress}
            {tab === "team" ? team : elites || <p className="empty">No boss with an elite skill is on this map.</p>}
            {tab === "team" && helps}
          </div>
        )}
        <Tabs tabs={[["team", "Your team"], ["dangers", "Dangers"], ["elites", "Elites"]]} at={tab} show={setTab} />
      </main>
    );
  }
  const most = mostOn(place);
  return (
    <main className="guide">
      <div className="top">
        <h1>{nameOfMap(map)}</h1>
        <span className="quiet">{[map.region, `about ${count(map.foes.hard, "foe")}`, most < 8 ? `parties of up to ${most}` : ""].filter(Boolean).join(", ")}</span>
        <div className="buttons">
          <a className="button" href={linkTo("map-viewer", null, { map: map.slug, mode: "hard" })}>
            <Sign of="map" />
            Map viewer
          </a>
          <a className="button" href={linkTo("team-finder", null, { map: map.slug, mode: "hard" })}>
            <Sign of="cup" />
            Find a better team
          </a>
        </div>
      </div>
      <section className="pane" aria-label="Map">
        {board}
      </section>
      {isChoosing ? (
        chooser
      ) : (
        <section className="pane" aria-label="Dangers">
          <div className="head">
            <h2>What is dangerous for your team</h2>
            {sum && <small>{`in ${count(sum.runs, "run")}`}</small>}
          </div>
          {progress}
          {dangers}
        </section>
      )}
      <div className="column">
        {team}
        {helps}
        {elites}
      </div>
    </main>
  );
}

function Progress({ guide: { doing, failed }, stop }: { guide: MadeGuide; stop: () => void }) {
  if (!doing && !failed) return null;
  return (
    <div className={failed ? "progress wrong" : "progress"} role="status">
      <span>{failed ? `The simulation failed. ${capital(failed)}` : wordsOf(doing!)}</span>
      {doing && (
        <button type="button" onClick={stop}>
          Stop
        </button>
      )}
      {doing?.of && <i className="bar" style={{ "--part": `${(doing.done / doing.of) * 100}%` }} />}
    </div>
  );
}
const wordsOf = ({ done, of, trying }: Doing) =>
  of !== null ? `${done} of ${count(of, "run")} played` : trying ? `${count(trying.tried, "change")} tried. Now: ${trying.words.slice(0, 2).join("; ")}` : `${count(done, "run")} to compare with`;

const died = (deaths: number) => (deaths === 0 ? "0" : deaths >= 10 ? amount(Math.round(deaths)) : deaths.toFixed(1));
const Figures = ({ team }: { team: MeasuredTeam }) => (
  <ul className="figures">
    <li>
      <b>{`${team.cleared} of ${team.runs}`}</b>
      clear it
    </li>
    <li>
      <b>{died(team.deaths)}</b>
      deaths a run
    </li>
    <li>
      <b>{team.seconds ? clock(team.seconds) : amount(team.left)}</b>
      {team.seconds ? "a run" : "foes left"}
    </li>
  </ul>
);

/** Changes of the team that do better. */
function Better({ guide: { better, entry, doing }, start, game }: { guide: MadeGuide; start: () => void; game: Known["game"] }) {
  const told = (it: Entry) => {
    const { cleared, runs, deaths, seconds } = totalOf(it);
    return `clears ${cleared} of ${count(runs, "run")}, ${died(deaths)} deaths in each${seconds ? `, ${clock(seconds)}` : ""}`;
  };
  return (
    <>
      {better ? (
        <>
          <ul className="changes">
            {better.changes.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
          <p className="in-game">
            <b>With that it {told(better)}.</b> Before: {told(entry)}.
          </p>
        </>
      ) : (
        <p className="in-game">Swap heroes and skills one at a time, and keep what surely helps. Your own bar stays. The longer it runs, the more it finds.</p>
      )}
      <div className="team-buttons">
        {!doing && (
          <button type="button" onClick={start}>
            <Sign of="play" size={14} />
            {better ? "Look for more" : "Try changes"}
          </button>
        )}
        {better && <OpenButton game={game} team={better.team} text="Open it in the build editor" isMain={false} />}
      </div>
    </>
  );
}

function ChooseTeam({ entries, leftOut, chosen, pick, close }: { entries: Entry[]; leftOut: LeftOut[]; chosen: Entry; pick: (key: string) => void; close: () => void }) {
  const own = entries.filter((it) => it.yours);
  const tooLarge = leftOut.filter((it) => it.isYours);
  const line = ({ key, name, team, yours }: Entry) => (
    <li key={key}>
      <button type="button" aria-current={key === chosen.key ? "true" : undefined} onClick={() => pick(key)}>
        <b>{shortOf(name)}</b>
        {yours === "open" && <small>Open in the build editor</small>}
        <Classes of={team.members.map((it) => it.profession)} />
      </button>
    </li>
  );
  return (
    <section className="pane choose-team" aria-label="Which team?">
      <div className="head">
        <h2>Which team do you take?</h2>
        <button type="button" className="plain" onClick={close}>
          Close
        </button>
      </div>
      <div className="scrolls">
        <h3>Your builds</h3>
        <ul className="teams">
          {own.map(line)}
          {tooLarge.map((it) => (
            <li key={it.key} className="is-out">
              <b>{it.name}</b>
              <small>{capital(it.why)}</small>
            </li>
          ))}
        </ul>
        {own.length + tooLarge.length === 0 && (
          <p className="quiet">
            None yet. Whatever you save in the <a href={linkTo("build-editor", null)}>build editor</a> is here.
          </p>
        )}
        <h3>Known teams</h3>
        <ul className="teams">{entries.filter((it) => !it.yours).map(line)}</ul>
      </div>
    </section>
  );
}

function Dangers({ files, dangers, list, chosen, choose }: {
  files: GuideFiles;
  dangers: MeasuredMap["dangers"];
  list: { current: HTMLOListElement | null };
  chosen: number | null;
  choose: (at: number | null) => void;
}) {
  const { skills: known, foes } = files.foes;
  const skills = useMemo(() => new Map(known.map((it) => [it.name, it])), []);
  const kinds = useMemo(() => new Map(foes.map((it): [string, Kinds] => [it.name, { profession: it.profession, skills: it.skills.map(([at]) => known[at]!.name) }])), []);
  const deaths = Math.max(...dangers.map((it) => it.deaths), 0);
  const harm = Math.max(...dangers.map((it) => it.harm ?? 0), 1);
  const chip = (name: string) => {
    const skill = skills.get(name);
    return skill && <SkillTile key={name} {...skill} title={name} />;
  };
  return (
    <ol ref={list} className="dangers">
      {dangers.map((danger, at) => {
        const { name, others } = namesOf(danger);
        const { does, helps } = adviceOf(danger, skills, kinds);
        return (
          <li key={danger.group}>
            <button type="button" aria-pressed={at === chosen} onClick={() => choose(at === chosen ? null : at)}>
              <span className="pin">{at + 1}</span>
              <span className="who">
                <b>{name}</b>
                <small>{others}</small>
              </span>
              <span className="tiles">{danger.skills.filter(([name]) => name !== "").slice(0, SKILLS).map(([name]) => chip(name))}</span>
              <span className="does">{does}</span>
              <span className="helps">{helps}</span>
              <span className="bar" style={{ "--part": `${(deaths > 0 ? danger.deaths / deaths : (danger.harm ?? 0) / harm) * 100}%` }} />
              <small className="deaths">{danger.deaths > 0 ? count(danger.deaths, "death") : `${amount(danger.harm ?? 0)} health a run`}</small>
            </button>
          </li>
        );
      })}
      {dangers.length === 0 && <li className="empty">Nothing here has hurt your team.</li>}
    </ol>
  );
}

const Pane = ({ title, more, children }: { title: string; more?: ReactNode; children: ReactNode }) => (
  <section className="pane">
    <div className="head">
      <h2>{title}</h2>
      {more}
    </div>
    {children}
  </section>
);

/** What a flight along the way tells about a danger. */
function stopOf(danger: MeasuredMap["dangers"][number], at: number): Stop {
  const { name, others } = namesOf(danger);
  return { is: "danger", at: danger.at, title: `${at + 1}. ${name}`, text: others && `${capital(others)}.` };
}

/**
 * The dangers with their numbers, the way of the fastest run that cleared the map, and a heatmap of all runs. Until the own team has played, the way is
 * that of the best known team.
 */
function DangerMap({ map, dangers, way: own, chosen, pick, heat }: Pick<MeasuredMap, "dangers" | "way"> & {
  map: MapOf;
  chosen: number | null;
  pick: (at: number) => void;
  heat: { what: What | null; runs: readonly Kept[] | null; choose: (what: What | null) => void } | null;
}) {
  const [best, setBest] = useState<MeasuredMap | null>(null);
  useEffect(() => {
    if (isMeasured(map.slug)) loadMeasured(map.slug).then(setBest, console.error);
  }, []);
  const isOwn = own.length > 1;
  const way = isOwn ? own : (best?.way ?? own);
  const outline = useOutline(map.id, map.hasGround);
  const ground = useMemo(() => outline && <path className="ground" d={outline.path} />, [outline]);
  const [what, runs] = [heat?.what ?? null, heat?.runs ?? null];
  const made = useMemo(() => {
    const spots = runs && what && what !== "loot" ? heatOf(runs)[what] : null;
    return spots && { spots, heat: new Heat(spots) };
  }, [runs, what]);
  const paint = useMemo(() => (made && what && outline && made.heat.highest > 0 ? paintOf(made.heat, what, new Path2D(outline.path)) : null), [made, outline]);
  const { over, ...along } = useAlong({ map: map.id, lines: [way], beside: (isOwn ? dangers : (best?.dangers ?? [])).map(stopOf) }, way);
  if (!outline) return <div className="board" />;
  const press = (_x: number, _y: number, away: (at: Point) => number) => {
    const [first] = dangers.map(({ at }, index) => ({ index, away: away(at) })).sort((a, b) => a.away - b.away);
    if (first && first.away < 24) pick(first.index);
  };
  return (
    <Board
      label={`${map.name} with its ${count(dangers.length, "danger")} and the way of the fastest run`}
      area={outline}
      ground={ground}
      land={{ map: map.id, within: [outline.path] }}
      {...along}
      press={press}
      paint={paint}
      marks={(place) => (
        <>
          {way.length > 1 && <path className="way" d={place.line(way)} />}
          {way[0] && (
            <g className="start" transform={`translate(${place.at(...way[0]).map(Math.round).join(" ")})`}>
              <circle r={11} />
              <text y={5}>S</text>
            </g>
          )}
          {/* The first one lies on top */}
          {dangers.map((danger, at) => ({ danger, at })).reverse().sort((a, b) => Number(a.at === chosen) - Number(b.at === chosen)).map(({ danger, at }) => (
            <g key={danger.group} className={at === chosen ? "danger is-chosen" : "danger"} transform={`translate(${place.at(...danger.at).map(Math.round).join(" ")})`}>
              <circle r={13} />
              <text y={5}>{at + 1}</text>
            </g>
          ))}
        </>
      )}
    >
      <div className="corner">
        {heat && (
          <HeatBox
            shown={{ what, from: "simulated" }}
            mode="hard"
            of={() => made?.spots ?? null}
            heat={made?.heat ?? null}
            choose={(it) => heat.choose(it.what)}
            isYours
          />
        )}
        {over}
      </div>
      {way.length > 1 && <p className="legend">The line is the way of {isOwn ? "your fastest run" : "the best known team"}, from S.</p>}
    </Board>
  );
}
