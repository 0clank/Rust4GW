// The team finder: what somebody has, the teams that go with it from the best one down, and the chosen one.

import type { ComponentChildren } from "preact";
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { playersHere, playJobs } from "../build-editor/browser";
import type { Game } from "../build-editor/numbers";
import { linkTo as linkToEditor } from "../build-editor/link";
import { lastTeam, savedTeams } from "../build-editor/store";
import type { Mode, Team } from "../build-editor/team";
import { Check, Part } from "../database/frame";
import { readOwned } from "../database/owned";
import { shortOf } from "../measured/links";
import { Classes, clock, MeasuredMaps } from "../measured/maps";
import { loadMeasured, type MeasuredMap } from "../measured/measured";
import { Bar } from "../site/bar";
import { slugOf, type MapOf } from "../site/data";
import { linkTo, nameOfMap, readNow, remember, setAddress, setNow } from "../site/now";
import { ClassTile, Sign, SkillTile, Tabs, useNarrow } from "../site/ui";
import { amount, capital, CLASSES, count } from "../site/words";
import { namesOf } from "../vanquish-guide/advice";
import { buildAt, keepBuild, type OwnBuild } from "./build";
import { changed, randomFrom, type Pool } from "./change";
import { Bar as SkillBar, BuildLines, ChooseBuild, ClassButtons } from "./choose";
import { hashOf } from "./hash";
import type { LeftOut } from "./fit";
import { inAddress, isOwned, keepHave, MOST_MERCENARIES, readHave, toggled, type Have } from "./have";
import type { Known } from "./main";
import { leftIn, leftInAll, leftOfYours, ranked, ROUNDS, totalOf, tryAll, tryChanges, tryYours, withRun, type Entry, type Job, type Trying } from "./search";
import { keepPlayed, keptOf, readPlayed, type Played } from "./store";
import { entriesOf, teamsFor, waysToPlay, yourTeams } from "./teams";

/** Lines of the list before "Show the others". */
const SHOWN = 20;

type Tab = "have" | "ranking" | "team";

export function TeamFinder({ maps, known }: { maps: MapOf[]; known: Known }) {
  const [place, setPlace] = useState(() => {
    const address = new URLSearchParams(location.search);
    const now = readNow();
    const slug = address.get("map") ?? now.map;
    const mode: Mode = (address.get("mode") ?? (address.has("map") ? "hard" : now.mode)) === "normal" ? "normal" : "hard";
    return { slug, mode };
  });
  const map = maps.find((it) => it.slug === place.slug) ?? null;
  const played = known.game.facts.maps.find((it) => it.id === map?.id && !it.farm);
  const choose = (map: MapOf | null, mode: Mode) => setPlace({ slug: map?.slug ?? null, mode });
  useEffect(() => {
    setAddress({ map: place.slug, mode: place.slug && place.mode });
    if (map) setNow({ map: map.slug, mode: place.mode });
  }, [place]);
  const bar = <Bar at="team-finder" choose={choose} />;
  if (!map || !played) {
    return (
      <>
        {bar}
        <MeasuredMaps name="Team finder" maps={maps} tool="team-finder">
          {map ? `${map.name} cannot be played in the simulation yet, because nobody has recorded its foes. ` : ""}
          Choose a map, and see which team clears it best with the heroes and skills you have.
        </MeasuredMaps>
      </>
    );
  }
  return (
    <>
      {bar}
      <OnMap key={`${map.slug} ${place.mode}`} map={map} mode={place.mode} known={known} />
    </>
  );
}

/** What is going on: a round, or changes. */
interface Now {
  /** Runs that are over, of so many. Changes have no end. */
  done: number;
  of: number;
  trying: Trying | null;
}

function OnMap({ map, mode, known }: { map: MapOf; mode: Mode; known: Known }) {
  const { game } = known;
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("ranking");
  const [have, setHave] = useState<Have>(() => readHave(location.search));
  const [mine] = useState(readOwned);
  const [measured, setMeasured] = useState<MeasuredMap | null | undefined>(mode === "hard" ? undefined : null);
  useEffect(() => {
    document.title = `${map.name} - Team finder - Rust4GW`;
    if (mode === "hard") loadMeasured(map.slug).then(setMeasured, () => setMeasured(null));
  }, []);
  const place = game.facts.maps.find((it) => it.id === map.id && !it.farm)!;
  const teams = useMemo(() => teamsFor(known, place, mode), []);
  const players = useMemo(() => waysToPlay(known), []);

  // What the build editor keeps in this browser. Somebody may go there and come back
  const readYours = () => yourTeams(savedTeams(game.basics), lastTeam(game.basics), teams);
  const [yours, setYours] = useState(readYours);
  useEffect(() => {
    const look = () => void (running.current || setYours(readYours()));
    addEventListener("focus", look);
    addEventListener("pageshow", look);
    return () => {
      removeEventListener("focus", look);
      removeEventListener("pageshow", look);
    };
  }, []);
  const build = useMemo(() => buildAt(game, have.build, players), [have.build]);
  /** Where to go back to on a phone. */
  const [isChoosing, setChoosing] = useState<Tab | null>(null);
  const goBack = () => {
    if (isChoosing) setTab(isChoosing);
    setChoosing(null);
  };

  // The own runs
  const kept = `${map.slug} ${mode}`;
  const sign = useMemo(() => hashOf(JSON.stringify(measured?.teams ?? [])), [measured]);
  const played = useRef<Played>({});
  const [version, setVersion] = useState(0);
  const [now, setProgress] = useState<Now | null>(null);
  const [failed, setFailed] = useState("");
  const [isChanging, setChanging] = useState(false);
  const running = useRef<AbortController | null>(null);
  useEffect(() => {
    if (measured === undefined) return;
    played.current = readPlayed(kept, sign);
    setVersion((it) => it + 1);
  }, [measured]);
  useEffect(() => () => running.current?.abort(), []);
  useEffect(() => {
    keepHave(have);
    setAddress(inAddress(have));
  }, [have]);

  const read = () => entriesOf(known, teams, players, { have, mine, measured: measured ?? null, played: played.current, build, yours, place, mode });
  const { entries, leftOut } = useMemo(read, [have, build, yours, measured, version]);
  const order = useMemo(() => ranked(entries), [entries]);
  const own = order.filter((it) => it.yours);
  const [chosen, choose] = useState<string | null>(null);
  const [isAll, showAll] = useState(false);
  const entry = order.find((it) => it.key === chosen) ?? order[0];

  const change = (next: Partial<Have>) => {
    running.current?.abort();
    setHave({ ...have, ...next });
  };
  const play = (build: OwnBuild | null) => {
    if (build) keepBuild(build);
    change({ build: build?.address ?? null });
    goBack();
  };
  const start = async (what: "all" | "yours") => {
    const stop = new AbortController();
    running.current = stop;
    setFailed("");
    setTab("ranking");
    const store = (entry: Entry) => {
      played.current = { ...played.current, [entry.key]: keptOf(entry) };
      keepPlayed(kept, sign, played.current);
      setVersion((it) => it + 1);
    };
    const current = () => read().entries;
    const play = (jobs: Job[], hear: Parameters<typeof tryAll>[2], signal: AbortSignal) => playJobs(game, jobs, hear, signal);
    const hear: Parameters<typeof tryAll>[2] = (job, run) => {
      const found = current().find((it) => it.key === job.key);
      if (found) store(withRun(found, run));
      setProgress((it) => it && { ...it, done: it.done + 1 });
    };
    setProgress({ done: 0, of: what === "yours" ? leftOfYours(current()).length : leftInAll(current()), trying: null });
    // So that a computer that is left alone does not go to sleep
    const awake = await navigator.wakeLock?.request("screen").catch(() => null);
    try {
      await (what === "yours" ? tryYours : tryAll)(current, play, hear, stop.signal);
      const [best] = ranked(current());
      if (what === "all" && isChanging && best) {
        const pool: Pool = {
          // A build that somebody has chosen stays
          players: build ? [] : players,
          heroes: teams.flatMap(({ team }) => team.members.slice(1).map((member) => ({ name: `the ${member.profession} of ${shortOf(team.name)}`, member }))),
        };
        const canHave = (skill: string) => !have.onlyMine || mine.has(slugOf(skill));
        const random = randomFrom(Date.now());
        await tryChanges(
          best,
          {
            change: (team: Team) => changed(game, team, pool, { have, mine, canHave }, random),
            play,
            hear,
            tell: (trying) => setProgress((it) => it && { ...it, trying }),
            found: (entry) => {
              store(entry);
              choose(null);
            },
            atOnce: playersHere(MOST_PLAYERS),
          },
          stop.signal,
        );
      }
    } catch (error) {
      if (!stop.signal.aborted) setFailed(error instanceof Error ? error.message : String(error));
    } finally {
      awake?.release().catch(() => null);
      // Another one may have begun
      if (running.current === stop) {
        running.current = null;
        setProgress(null);
      }
      remember({ tool: "team-finder", title: `${nameOfMap(map)}, ${mode} mode`, note: `team finder, ${count(entries.length, "team")}`, link: `${location.pathname}${location.search}` });
    }
  };

  const runs = order.reduce((sum, it) => sum + totalOf(it).runs, 0);
  const haveList = isChoosing ? (
    <ChooseBuild game={game} players={players} yours={yours} now={build} choose={play} close={goBack} />
  ) : (
    <HaveList have={have} build={build} change={change} choose={() => setChoosing("have")} known={known} />
  );
  const tries = (
    <Part name="Try">
      <div class="toggles tries">
        <button type="button" aria-pressed={!isChanging} disabled={now !== null} onClick={() => setChanging(false)}>
          {count(teams.length, "known team")}
        </button>
        <button type="button" aria-pressed={isChanging} disabled={now !== null} onClick={() => setChanging(true)}>
          And change them
        </button>
      </div>
      <p class="quiet">
        {isChanging
          ? "Changing swaps heroes and skills one at a time and keeps what helps. Let it run overnight, and keep this page open."
          : "The best ones play up to 50 times. That takes a few minutes on a computer, and longer on a phone."}
      </p>
    </Part>
  );
  const go = now ? (
    <button type="button" class="act" onClick={() => running.current?.abort()}>
      Stop
    </button>
  ) : (
    <button type="button" class="act" disabled={entries.length === 0 || measured === undefined} onClick={() => void start("all")}>
      <Sign of="play" size={14} />
      Find the best team
    </button>
  );
  const progress = (now || failed) && (
    <p class={failed ? "progress wrong" : "progress"} role="status">
      {failed ? `The simulation failed. ${failed}` : now?.trying ? `${count(now.trying.tried, "change")} tried. Now: ${now.trying.words.slice(0, 2).join("; ")}` : `${amount(now!.done)} of about ${amount(now!.of)} runs played`}
      {now && !now.trying && <span class="bar" style={{ "--part": `${Math.min(100, (now.done / Math.max(1, now.of)) * 100)}%` }} />}
    </p>
  );
  const ranks = new Map(order.map((it, at) => [it, at + 1]));
  const theirs = order.filter((it) => !it.yours);
  const shown = isAll ? theirs : theirs.slice(0, SHOWN);
  const yoursOut = leftOut.filter((it) => it.isYours);
  const theirsOut = leftOut.filter((it) => !it.isYours);
  const others = theirs.length - shown.length + theirsOut.length;
  const tryOwn = leftOfYours(entries).length > 0 && !now && measured !== undefined && (
    <button type="button" onClick={() => void start("yours")}>
      <Sign of="play" size={13} />
      {own.length === 1 ? "Try it" : "Try them"}
    </button>
  );
  const noneSaved = own.length + yoursOut.length === 0 && (
    <p class="quiet">
      None yet. Whatever you save in the <a href={linkTo("build-editor", null, { map: map.slug })}>build editor</a> plays here too.
    </p>
  );
  const more = (isAll || others > 0) && (
    <button type="button" class="plain" onClick={() => showAll(!isAll)}>
      {isAll ? "Show only the best" : `Show the other ${amount(others)}`}
    </button>
  );
  const none = theirs.length === 0 && <p class="empty">No known team goes with what you have. Add a class, more heroes or mercenaries.</p>;
  const pick = (key: string) => {
    choose(key);
    if (isNarrow) setTab("team");
  };
  const title = <CopyLink />;
  const told = `${count(entries.length, "team")}, ${runs === 0 ? "nobody has played yet" : `tried in ${count(runs, "run")}`}`;
  const chosenTeam = entry && <Chosen key={entry.key} entry={entry} isBest={entry === order[0]} map={map} measured={measured ?? null} known={known} />;

  const card = (it: Entry) => (
    <li key={it.key}>
      <button type="button" class={it === entry ? "is-chosen" : ""} onClick={() => pick(it.key)}>
        <TeamCard entry={it} rank={ranks.get(it)!} />
      </button>
    </li>
  );
  const row = (it: Entry) => <TeamRow key={it.key} entry={it} rank={ranks.get(it)!} isChosen={it === entry} choose={() => choose(it.key)} />;
  const outRow = ({ key, name, why }: LeftOut) => (
    <tr key={key} class="is-out">
      <td />
      <td />
      <td class="name">{shortOf(name)}</td>
      <td colSpan={3}>{capital(why)}</td>
    </tr>
  );

  if (isNarrow) {
    return (
      <main class="finder is-narrow">
        {tab === "have" ? (
          <section class="pane scrolls haves">
            {haveList}
            {!isChoosing && tries}
          </section>
        ) : tab === "ranking" ? (
          <section class="pane scrolls">
            <div class="intro">
              <h1>Best teams</h1>
              {title}
              <p class="quiet">{told}</p>
              {progress}
            </div>
            <button
              type="button"
              class="you-play"
              onClick={() => {
                setChoosing("ranking");
                setTab("have");
              }}
            >
              <span>You play</span>
              {build && <ClassTile of={build.member.profession} />}
              <b>{build ? capital(build.name) : "what each team brings"}</b>
              <em>{build ? "Change" : "Choose"}</em>
            </button>
            <div class="group">
              <h2>Your builds</h2>
              {tryOwn}
              {noneSaved}
            </div>
            <ol class="cards">
              {own.map((it) => card(it))}
              {yoursOut.map((it) => (
                <LeftOutCard key={it.key} name={it.name} why={it.why} />
              ))}
            </ol>
            <div class="group">
              <h2>Known teams</h2>
            </div>
            {none}
            <ol class="cards">
              {shown.map((it) => card(it))}
              {isAll && theirsOut.map((it) => <LeftOutCard key={it.key} name={it.name} why={it.why} />)}
            </ol>
            {more}
          </section>
        ) : (
          <section class="pane scrolls">{chosenTeam ?? none}</section>
        )}
        {tab !== "team" && !(tab === "have" && isChoosing) && <div class="go">{tab === "ranking" && !now && runs > 0 && order[0] ? <OpenButton game={game} team={order[0].team} text="Open the best one in the build editor" /> : go}</div>}
        <Tabs tabs={[["have", "What you have"], ["ranking", "Ranking"], ["team", "Team"]]} at={tab} show={setTab} />
      </main>
    );
  }
  return (
    <main class="finder">
      <section class="pane" aria-label="What you have">
        <div class="head">
          <h2>What you have</h2>
        </div>
        <div class="haves">
          {haveList}
          {!isChoosing && tries}
        </div>
        {!isChoosing && <div class="go">{go}</div>}
      </section>
      <section class="pane list" aria-label="Teams">
        <div class="intro">
          <h1>{`${nameOfMap(map)}, ${mode} mode`}</h1>
          <span class="quiet">{told}</span>
          {title}
        </div>
        <Rounds entries={entries} />
        {progress}
        <div class="rows">
            <table>
              <thead>
                <tr>
                  <th />
                  <th>Team</th>
                  <th />
                  <th>Clears the map</th>
                  <th class="number">Deaths</th>
                  <th class="number">Time</th>
                </tr>
              </thead>
              <tbody>
                <tr class="group">
                  <th colSpan={6}>
                    <div>
                      <h2>Your builds</h2>
                      {tryOwn}
                      {noneSaved}
                    </div>
                  </th>
                </tr>
                {own.map(row)}
                {yoursOut.map(outRow)}
              </tbody>
              <tbody>
                <tr class="group">
                  <th colSpan={6}>
                    <div>
                      <h2>Known teams</h2>
                      {none}
                    </div>
                  </th>
                </tr>
                {shown.map(row)}
                {isAll && theirsOut.map(outRow)}
              </tbody>
            </table>
        </div>
        <footer>
          <span>Averages of one run.</span>
          {more}
        </footer>
      </section>
      <section class="pane" aria-label="Chosen team">
        {chosenTeam}
      </section>
    </main>
  );
}

/** More than any device plays at once. */
const MOST_PLAYERS = 99;

function CopyLink() {
  const [said, setSaid] = useState("");
  const copy = () => {
    navigator.clipboard.writeText(location.href).then(() => setSaid("Copied"), () => setSaid("Not allowed"));
    setTimeout(() => setSaid(""), 2_000);
  };
  return (
    <button type="button" class="copy" onClick={copy}>
      <Sign of="link" size={15} />
      {said || "Copy link"}
    </button>
  );
}

const shares = ({ cleared, runs }: { cleared: number; runs: number }) => (runs === 0 ? "not tried yet" : `${amount(cleared)} of ${amount(runs)}`);
const tone = ({ cleared, runs }: { cleared: number; runs: number }) => (cleared >= runs * 0.75 ? "is-good" : "is-fair");
const tenths = (value: number) => (value === 0 || value >= 10 ? amount(Math.round(value)) : value.toFixed(1));
/** What was changed last, or that it is only open in the build editor. */
const noteOf = ({ changes, yours }: Entry) => changes.at(-1) ?? (yours === "open" ? "open in the build editor" : undefined);
/** With another player it may do as well, until somebody tries it. */
const resultOf = (entry: Entry) => {
  const total = totalOf(entry);
  return total.runs === 0 && entry.hint.runs > 0 ? `maybe ${shares(entry.hint)}` : shares(total);
};

function TeamRow({ entry, rank, isChosen, choose }: { entry: Entry; rank: number; isChosen: boolean; choose: () => void }) {
  const total = totalOf(entry);
  return (
    <tr class={isChosen ? "is-chosen" : undefined} onClick={choose}>
      <td class="quiet number">{total.runs > 0 && rank}</td>
      <td>
        <Classes of={entry.team.members.map((it) => it.profession)} />
      </td>
      <td class="name">
        <button type="button" class="bare" aria-pressed={isChosen} title={entry.name}>
          {shortOf(entry.name)}
          {noteOf(entry) && <small>{noteOf(entry)}</small>}
        </button>
      </td>
      <td class="share">
        {total.runs > 0 && <span class={`bar ${tone(total)}`} style={{ "--part": `${(total.cleared / total.runs) * 100}%` }} />}
        <span class={total.runs > 0 ? "" : "quiet"}>{resultOf(entry)}</span>
      </td>
      <td class="number">{total.runs > 0 && tenths(total.deaths)}</td>
      <td class="number">{total.seconds && clock(total.seconds)}</td>
    </tr>
  );
}

function TeamCard({ entry, rank }: { entry: Entry; rank: number }) {
  const total = totalOf(entry);
  return (
    <>
      <b>{shortOf(entry.name)}</b>
      <b class={total.runs > 0 ? tone(total) : "quiet"}>{resultOf(entry)}</b>
      {noteOf(entry) && <small class="changed">{capital(noteOf(entry)!)}</small>}
      <Classes of={entry.team.members.map((it) => it.profession)} />
      <small>{total.runs > 0 && `${entry.yours ? `number ${rank}, ` : ""}${count(Number(tenths(total.deaths).replace(",", "")), "death")}${total.seconds ? `, ${clock(total.seconds)}` : ""}`}</small>
    </>
  );
}

const LeftOutCard = ({ name, why }: { name: string; why: string }) => (
  <li class="is-out">
    <b>{shortOf(name)}</b>
    <small>{capital(why)}</small>
  </li>
);

/** "24 best, 10 runs each", and whether they have them. */
function Rounds({ entries }: { entries: Entry[] }) {
  return (
    <ol class="rounds">
      {ROUNDS.map((round, at) => {
        const isDone = entries.length > 0 && leftIn(round, entries).length === 0;
        const teams = Math.min(round.teams, entries.length);
        return (
          <li key={round.runs} class={isDone ? "is-done" : ""}>
            <span>{isDone ? <Sign of="check" size={14} /> : at + 1}</span>
            <b>{at === 0 ? count(teams, "team") : `${amount(teams)} best`}</b>
            {`${round.runs} runs each`}
          </li>
        );
      })}
    </ol>
  );
}

function HaveList({ have, build, change, choose, known: { game } }: { have: Have; build: OwnBuild | null; change: (next: Partial<Have>) => void; choose: () => void; known: Known }) {
  const heroes = game.facts.heroes.filter((it) => it.profession !== null);
  const owned = heroes.filter((it) => isOwned(have, it.name)).length;
  return (
    <>
      <section class="part">
        <h3 class="with-count">
          You play
          {build && (
            <button type="button" class="plain" onClick={() => change({ build: null })}>
              Any build
            </button>
          )}
        </h3>
        <button type="button" class="your-build" onClick={choose}>
          {build ? (
            <BuildLines game={game} build={build} />
          ) : (
            <>
              <Sign of="search" size={15} />
              Choose your build
            </>
          )}
        </button>
        {build ? (
          <p class="quiet">{build.gear ? `Every team gets you with this build. A code has no armor and no weapons, so you wear those of "${capital(build.gear)}".` : "Every team gets you with this build."}</p>
        ) : (
          <>
            <p class="quiet">Or a class, and every team gets its best build for you.</p>
            <ClassButtons chosen={have.classes} choose={(classes) => change({ classes })} />
          </>
        )}
      </section>
      <section class="part">
        <h3 class="with-count">
          Your heroes
          <span>{`${owned} of ${heroes.length}`}</span>
        </h3>
        <ul class="heroes">
          {CLASSES.map((profession) => (
            <li key={profession}>
              <ClassTile of={profession} />
              {heroes
                .filter((it) => it.profession === profession)
                .map((it) => (
                  <button key={it.id} type="button" aria-pressed={isOwned(have, it.name)} title={it.name} onClick={() => change({ without: toggled(have.without, slugOf(it.name)) })}>
                    {SHORT[it.name] ?? it.name.split(" ")[0]}
                  </button>
                ))}
            </li>
          ))}
        </ul>
        <div class="mercenaries">
          <span>Mercenaries</span>
          <button type="button" aria-label="One less" disabled={have.mercenaries === 0} onClick={() => change({ mercenaries: have.mercenaries - 1 })}>
            −
          </button>
          <b>{have.mercenaries}</b>
          <button type="button" aria-label="One more" disabled={have.mercenaries === MOST_MERCENARIES} onClick={() => change({ mercenaries: have.mercenaries + 1 })}>
            +
          </button>
        </div>
      </section>
      <Part name="Skills">
        <Check name="All skills, PvE skills too" is={have.pve} set={(pve) => change({ pve })} />
        <Check name="Only elites that I have" is={have.onlyMine} set={(onlyMine) => change({ onlyMine })} />
        <a href={linkTo("foes", null, { elite: "all" })}>Tick yours in the foe database</a>
      </Part>
    </>
  );
}

/** Heroes whose first word is not the one that people know them by. */
const SHORT: Record<string, string> = { "Master of Whispers": "Whispers", "Acolyte Jin": "Jin", "Acolyte Sousuke": "Sousuke", "General Morgahn": "Morgahn", "Ghost of Althea": "Althea" };

/** The build editor gets the whole team in the link, and maybe a simulation to play. */
function OpenButton({ game, team, runs = null, text }: { game: Game; team: Team; runs?: number | null; text: string }) {
  const [failed, setFailed] = useState(false);
  const open = () =>
    linkToEditor(game, { team, simulation: runs === null ? null : { runs, seed: 1 } }).then(
      (hash) => location.assign(`/build-editor${hash}`),
      () => setFailed(true),
    );
  return (
    <button type="button" class={runs === null ? "button is-main" : "button"} onClick={() => void open()}>
      {runs !== null && <Sign of="play" size={13} />}
      {failed ? "This team does not fit into a link" : text}
    </button>
  );
}

function Chosen({ entry, isBest, map, measured, known: { game } }: { entry: Entry; isBest: boolean; map: MapOf; measured: MeasuredMap | null; known: Known }) {
  const total = totalOf(entry);
  const skill = (id: number) => game.skills.get(id);
  const elites = [...new Set(entry.team.members.flatMap((it) => it.skills))].flatMap((id) => (skill(id)?.elite ? [skill(id)!] : []));
  const danger = measured?.dangers[0];
  const line = (picture: ComponentChildren, text: ComponentChildren, link: ComponentChildren) => (
    <div class="line">
      {picture}
      <span>{text}</span>
      {link}
    </div>
  );
  return (
    <>
      <div class="head">
        <h2>{isBest ? "Best team" : shortOf(entry.name)}</h2>
        <small>{total.runs > 0 ? `clears ${shares(total)} runs` : "not tried yet"}</small>
      </div>
      <div class="members">
        {entry.changes.length > 0 && (
          <ul class="changes">
            {entry.changes.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
        )}
        <ul>
          {entry.team.members.map((it, at) => (
            <li key={at}>
              <span>
                <b>{it.name}</b>
                <small>{[it.profession, it.secondary].filter((it) => it !== null).map(capital).join(" and ")}</small>
              </span>
              <SkillBar game={game} member={it} />
            </li>
          ))}
        </ul>
        {danger && line(<Sign of="skull" size={17} />, <>Most teams lose people at <b>{namesOf(danger).name}</b></>, <a href={linkTo("vanquish-guide", map.slug)}>See why</a>)}
      </div>
      {elites.length > 0 &&
        line(
          <span class="skills">
            {elites.map((it) => (
              <SkillTile key={it.id} {...it} title={it.name} />
            ))}
          </span>,
          null,
          <a href={linkTo("foes", null, { elite: "all", skills: elites.map((it) => slugOf(it.name)).join("."), mode: "hard" })}>{`Where to get ${elites.length === 1 ? "it" : `these ${elites.length}`}`}</a>,
        )}
      <div class="card-buttons">
        <OpenButton game={game} team={entry.team} text="Open in the build editor" />
        <OpenButton game={game} team={entry.team} runs={1} text="Watch a run" />
      </div>
    </>
  );
}
