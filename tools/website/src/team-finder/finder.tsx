// The team finder: what somebody has, the teams that go with it from the best one down, and the chosen one.

import type { ComponentChildren } from "preact";
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { playersHere, playJobs } from "../build-editor/browser";
import type { Game } from "../build-editor/numbers";
import { linkTo as linkToEditor } from "../build-editor/link";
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
import { amount, capital, CLASSES, count, LETTERS } from "../site/words";
import { namesOf } from "../vanquish-guide/advice";
import { changed, hashOf, randomFrom, type Pool } from "./change";
import { inAddress, isOwned, keepHave, MOST_MERCENARIES, readHave, toggled, type Have } from "./have";
import type { Known } from "./main";
import { leftIn, leftInAll, ranked, ROUNDS, totalOf, tryAll, tryChanges, withRun, type Entry, type Job, type Trying } from "./search";
import { keepPlayed, keptOf, readPlayed, type Played } from "./store";
import { entriesOf, teamsFor, waysToPlay } from "./teams";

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
  const teams = useMemo(() => teamsFor(known, game.facts.maps.find((it) => it.id === map.id && !it.farm)!, mode), []);
  const players = useMemo(() => waysToPlay(known), []);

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

  const read = () => entriesOf(known, teams, players, { have, mine, measured: measured ?? null, played: played.current });
  const { entries, leftOut } = useMemo(read, [have, measured, version]);
  const order = useMemo(() => ranked(entries), [entries]);
  const [chosen, choose] = useState<string | null>(null);
  const [isAll, showAll] = useState(false);
  const entry = order.find((it) => it.key === chosen) ?? order[0];

  const change = (next: Partial<Have>) => {
    running.current?.abort();
    setHave({ ...have, ...next });
  };
  const start = async () => {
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
    setProgress({ done: 0, of: leftInAll(current()), trying: null });
    // So that a computer that is left alone does not go to sleep
    const awake = await navigator.wakeLock?.request("screen").catch(() => null);
    try {
      await tryAll(current, play, hear, stop.signal);
      const [best] = ranked(current());
      if (isChanging && best) {
        const pool: Pool = {
          players,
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
  const haveList = <HaveList have={have} change={change} known={known} />;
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
    <button type="button" class="act" disabled={entries.length === 0 || measured === undefined} onClick={() => void start()}>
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
  const shown = isAll ? order : order.slice(0, SHOWN);
  const others = order.length - SHOWN + leftOut.length;
  const more = others > 0 && (
    <button type="button" class="plain" onClick={() => showAll(!isAll)}>
      {isAll ? "Show only the best" : `Show the other ${amount(others)}`}
    </button>
  );
  const none = order.length === 0 && <p class="empty">No known team goes with what you have. Add a class, more heroes or mercenaries.</p>;
  const pick = (key: string) => {
    choose(key);
    if (isNarrow) setTab("team");
  };
  const title = <CopyLink />;
  const told = `${count(entries.length, "team")}, ${runs === 0 ? "nobody has played yet" : `tried in ${count(runs, "run")}`}`;
  const chosenTeam = entry && <Chosen key={entry.key} entry={entry} isBest={entry === order[0]} map={map} measured={measured ?? null} known={known} />;

  if (isNarrow) {
    return (
      <main class="finder is-narrow">
        {tab === "have" ? (
          <section class="pane scrolls haves">
            {haveList}
            {tries}
          </section>
        ) : tab === "ranking" ? (
          <section class="pane scrolls">
            <div class="intro">
              <h1>Best teams</h1>
              {title}
              <p class="quiet">{told}</p>
              {progress}
            </div>
            {none}
            <ol class="cards">
              {shown.map((it) => (
                <li key={it.key}>
                  <button type="button" class={it === entry ? "is-chosen" : ""} onClick={() => pick(it.key)}>
                    <TeamCard entry={it} />
                  </button>
                </li>
              ))}
              {isAll && leftOut.map((it) => <LeftOutCard key={it.key} name={it.name} why={it.why} />)}
            </ol>
            {more}
          </section>
        ) : (
          <section class="pane scrolls">{chosenTeam ?? none}</section>
        )}
        {tab !== "team" && <div class="go">{tab === "ranking" && !now && runs > 0 && order[0] ? <OpenButton game={game} team={order[0].team} text="Open the best one in the build editor" /> : go}</div>}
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
          {tries}
        </div>
        <div class="go">{go}</div>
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
          {none || (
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
                {shown.map((it, at) => (
                  <TeamRow key={it.key} entry={it} at={at} isChosen={it === entry} choose={() => choose(it.key)} />
                ))}
                {isAll &&
                  leftOut.map((it) => (
                    <tr key={it.key} class="is-out">
                      <td />
                      <td />
                      <td class="name">{shortOf(it.name)}</td>
                      <td colSpan={3}>{capital(it.why)}</td>
                    </tr>
                  ))}
              </tbody>
            </table>
          )}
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
const lastChange = ({ changes }: Entry) => changes.at(-1);

function TeamRow({ entry, at, isChosen, choose }: { entry: Entry; at: number; isChosen: boolean; choose: () => void }) {
  const total = totalOf(entry);
  return (
    <tr class={isChosen ? "is-chosen" : undefined} onClick={choose}>
      <td class="quiet number">{at + 1}</td>
      <td>
        <Classes of={entry.team.members.map((it) => it.profession)} />
      </td>
      <td class="name">
        <button type="button" class="bare" aria-pressed={isChosen} title={entry.name}>
          {shortOf(entry.name)}
          {lastChange(entry) && <small>{lastChange(entry)}</small>}
        </button>
      </td>
      <td class="share">
        {total.runs > 0 && <span class={`bar ${tone(total)}`} style={{ "--part": `${(total.cleared / total.runs) * 100}%` }} />}
        <span class={total.runs > 0 ? "" : "quiet"}>{shares(total)}</span>
      </td>
      <td class="number">{total.runs > 0 && tenths(total.deaths)}</td>
      <td class="number">{total.seconds && clock(total.seconds)}</td>
    </tr>
  );
}

function TeamCard({ entry }: { entry: Entry }) {
  const total = totalOf(entry);
  return (
    <>
      <b>{shortOf(entry.name)}</b>
      <b class={total.runs > 0 ? tone(total) : "quiet"}>{shares(total)}</b>
      {lastChange(entry) && <small class="changed">{lastChange(entry)}</small>}
      <Classes of={entry.team.members.map((it) => it.profession)} />
      <small>{total.runs > 0 && `${count(Number(tenths(total.deaths).replace(",", "")), "death")}${total.seconds ? `, ${clock(total.seconds)}` : ""}`}</small>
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

function HaveList({ have, change, known: { game } }: { have: Have; change: (next: Partial<Have>) => void; known: Known }) {
  const heroes = game.facts.heroes.filter((it) => it.profession !== null);
  const owned = heroes.filter((it) => isOwned(have, it.name)).length;
  return (
    <>
      <Part name="You can play">
        <div class={have.classes.length > 0 ? "classes is-chosen" : "classes"}>
          {CLASSES.map((it) => (
            <button key={it} type="button" class={`of-${it}`} aria-pressed={have.classes.includes(it)} aria-label={capital(it)} title={capital(it)} onClick={() => change({ classes: toggled(have.classes, it) })}>
              {LETTERS[it]}
            </button>
          ))}
        </div>
        {have.classes.length === 0 && <p class="quiet">Any class. Choose yours, and you see only teams that you can play.</p>}
      </Part>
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
              <span class="skills">
                {it.skills.map((id, slot) => {
                  const own = skill(id);
                  return <SkillTile key={slot} name={own?.name ?? ""} profession={own?.profession ?? null} elite={own?.elite ?? false} title={own?.name} />;
                })}
              </span>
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
