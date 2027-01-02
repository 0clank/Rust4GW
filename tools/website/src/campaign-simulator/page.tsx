// How a new character gets through the whole story of Factions in the simulation: /campaign-simulator. Some stories were played before, and
// this device can play any other.

import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useMemo, useRef, useState } from "react";
import { Check, Choice, useChosen, useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { slugOf, type MapOf } from "../site/data";
import { LoadingPart, LoadingScreen } from "../site/loading";
import { NEEDS, openedTool } from "../site/needs";
import { linkTo, nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { amount, capital, clock, count, plain, whyOf } from "../site/words";
import { LevelChart } from "./chart";
import { askFirst, FIRST } from "./first";
import { play } from "./play";
import { BEGINNERS, chaptersOf, NOTHING, SIDES, sumOf, whyLeftOut, type Event, type Kind, type Played, type Step, type Story, type Wanted } from "./story";

const SIDE_NAMES = { kurzick: "Kurzicks", luxon: "Luxons" };
const SIGNS = { quest: "quest", mission: "flag", gear: "swords", heroes: "team", points: "star" } as const satisfies Record<Kind, string>;
const KINDS: Record<Kind, string> = { quest: "Quests", mission: "Mission", gear: "Skills and gear", heroes: "Heroes", points: "Faction points" };

type Get = (name: string) => string | null;

/** The settings in the address of the page. Those that stand there as at first are left out. */
function readWanted(get: Get): Wanted {
  const seed = Number(get("run") ?? FIRST.seed);
  return {
    profession: BEGINNERS.find((it) => it === get("class")) ?? FIRST.profession,
    side: SIDES.find((it) => it === get("side")) ?? FIRST.side,
    mercenaries: get("mercenaries") !== "no",
    quickHeroes: get("heroes") !== "no",
    sideQuests: get("quests") === "side",
    seed: Number.isInteger(seed) && seed > 0 && seed < 2 ** 31 ? seed : FIRST.seed,
  };
}

const valuesOf = ({ profession, side, mercenaries, quickHeroes, sideQuests, seed }: Wanted) => ({
  class: profession === FIRST.profession ? null : profession,
  side: side === FIRST.side ? null : side,
  mercenaries: mercenaries ? null : "no",
  heroes: quickHeroes ? null : "no",
  quests: sideQuests ? "side" : null,
  run: seed === FIRST.seed ? null : String(seed),
});

export function CampaignSimulatorPage() {
  const chosen = useChosen("campaign-simulator");
  const { files, failed } = useFiles(...NEEDS["campaign-simulator"]);
  return (
    <>
      <Bar at="campaign-simulator" choose={chosen.choose} />
      {files ? <Opened maps={files.maps.maps} chosen={chosen} /> : <LoadingScreen of={openedTool("campaign-simulator")} failed={failed} />}
    </>
  );
}

/** What is shown, and the settings that it was played with. */
interface Shown {
  of: string;
  /** `null` if nobody has played it with these settings. */
  story: Story | null;
  isPlaying: boolean;
  failed: string;
}

function Opened({ maps, chosen }: { maps: readonly MapOf[]; chosen: ReturnType<typeof useChosen> }) {
  const wanted = readWanted(chosen.address.get);
  const of = JSON.stringify(wanted);
  const [shown, setShown] = useState<Shown | null>(null);
  const playing = useRef<AbortController | null>(null);
  useEffect(() => {
    let isHere = true;
    askFirst(wanted).then(
      (story) => isHere && setShown({ of, story, isPlaying: false, failed: "" }),
      (error: unknown) => isHere && setShown({ of, story: null, isPlaying: false, failed: whyOf(error) }),
    );
    return () => {
      isHere = false;
      playing.current?.abort();
    };
  }, [of]);
  const start = () => {
    const stop = (playing.current = new AbortController());
    const tell = (next: Partial<Shown>) => stop.signal.aborted || setShown((now) => ({ ...now!, ...next }));
    tell({ story: NOTHING, isPlaying: true, failed: "" });
    play(wanted, (story) => tell({ story }), stop.signal).then(
      () => tell({ isPlaying: false }),
      (error: unknown) => tell({ isPlaying: false, failed: whyOf(error) }),
    );
  };
  const end = () => {
    playing.current?.abort();
    setShown((now) => now && { ...now, isPlaying: false });
  };
  const set = (next: Partial<Wanted>) => chosen.set(valuesOf({ ...wanted, ...next }));
  const now = shown?.of === of ? shown : null;
  return (
    <main className="campaign-simulator">
      <section className="pane told-settings" aria-label="Who plays">
        <div className="head">
          <h1>Campaign simulator</h1>
          <small>Factions</small>
        </div>
        <p>A new character goes through the whole story, from the first quest to the last mission. Everything is simulated: fights, quests, levels and gear.</p>
        <label className="choose">
          <span>Class</span>
          <Choice label="Class" options={BEGINNERS.map((it) => ({ value: it, name: capital(it) }))} value={wanted.profession} choose={(it) => set({ profession: BEGINNERS.find((one) => one === it)! })} />
        </label>
        <label className="choose">
          <span>Side in the war</span>
          <Choice label="Side in the war" options={SIDES.map((it) => ({ value: it, name: SIDE_NAMES[it] }))} value={wanted.side} choose={(it) => set({ side: SIDES.find((one) => one === it)! })} />
        </label>
        <Check name="Seven mercenary heroes" is={wanted.mercenaries} set={(it) => set({ mercenaries: it })} />
        <Check name="Heroes from the Eye of the North" is={wanted.quickHeroes} set={(it) => set({ quickHeroes: it })} />
        <Check name="Side quests too" is={wanted.sideQuests} set={(it) => set({ sideQuests: it })} />
        <div className="told-play">
          {now?.isPlaying ? (
            <button type="button" onClick={end}>
              <Sign of="close" size={14} />
              Stop
            </button>
          ) : (
            <button type="button" className="act" disabled={!now} onClick={start}>
              <Sign of="play" size={14} />
              {now?.story ? "Play it again here" : "Play it here"}
            </button>
          )}
          <button type="button" disabled={now?.isPlaying} onClick={() => set({ seed: wanted.seed + 1 })} title="The same settings, but foes and luck are different">
            Another run
          </button>
        </div>
        <p className="quiet">{wanted.seed === FIRST.seed ? "" : `Run ${amount(wanted.seed)}. `}Your computer needs about three minutes for a whole story.</p>
        {now?.failed && (
          <p className="wrong" role="alert">
            It could not be played. {now.failed}
          </p>
        )}
      </section>
      {now?.story ? <Told key={of} story={now.story} isPlaying={now.isPlaying} wanted={wanted} maps={maps} /> : now ? <Unplayed /> : <LoadingPart what="Loading the story" isBig />}
    </main>
  );
}

const Unplayed = () => <p className="pane empty">Nobody has played the story with these settings yet. Play it here, and each step shows up as soon as it is done.</p>;

function Told({ story, isPlaying, wanted, maps }: { story: Story; isPlaying: boolean; wanted: Wanted; maps: readonly MapOf[] }) {
  const { steps, played } = story;
  const byId = useMemo(() => new Map(maps.map((it) => [it.id, it])), [maps]);
  const byIndex = new Map(played.map((it) => [it.index, it]));
  const next = isPlaying ? steps.find(([index]) => !byIndex.has(index)) : undefined;
  if (steps.length === 0) return <LoadingPart what={isPlaying ? "Loading the maps and the program" : "Nothing was played"} isBig />;
  return (
    <div className="told-story">
      <section className="pane" aria-label="The whole story">
        <Sums story={story} next={next} />
        <LevelChart story={story} side={wanted.side} />
        <Party of={played.at(-1)} />
      </section>
      {chaptersOf(steps, wanted.side).map((chapter) => (
        <section key={chapter.name} className="pane told-steps">
          <div className="head">
            <h2>{chapter.name}</h2>
            <small className="last number">{clock(sumOf(chapter.steps.flatMap(([index]) => byIndex.get(index) ?? [])).seconds)}</small>
          </div>
          <ol>
            {chapter.steps
              .filter(([index]) => whyLeftOut(byIndex.get(index)) === null)
              .map((it) => (
                <StepLine key={it[0]} step={it} played={byIndex.get(it[0])} isNext={it === next} maps={byId} />
              ))}
          </ol>
          <LeftOut all={chapter.steps.flatMap(([index]) => byIndex.get(index) ?? [])} />
        </section>
      ))}
    </div>
  );
}

/** The steps without anything to do, by the reason. */
function LeftOut({ all }: { all: readonly Played[] }) {
  const byReason = new Map<string, string[]>();
  for (const it of all) {
    const why = whyLeftOut(it);
    if (why !== null) byReason.set(why, [...(byReason.get(why) ?? []), it.name]);
  }
  return [...byReason].map(([why, names]) => (
    <p key={why} className="told-left-out">
      Left out, because {why}: {names.join(", ")}
    </p>
  ));
}

function Sums({ story: { steps, played, isOver }, next }: { story: Story; next: Step | undefined }) {
  const { seconds, level, deaths, defeats, failed } = sumOf(played);
  return (
    <>
      <div className="head">
        <h2>{isOver ? "The whole story" : next ? `Plays ${next[1]}` : "Stopped"}</h2>
        <small className="last number">
          {played.length} of {count(steps.length, "step")}
        </small>
      </div>
      <dl className="told-sums">
        <Sum name="Time in the game" value={clock(seconds)} />
        <Sum name="Level" value={String(level)} />
        <Sum name="Your character died" value={times(deaths)} />
        <Sum name="The party lost" value={times(defeats)} />
        <Sum name="Steps not finished" value={failed.length === 0 ? "None" : String(failed.length)} />
      </dl>
    </>
  );
}

const times = (value: number) => (value === 0 ? "Never" : value === 1 ? "Once" : `${amount(value)} times`);
const Sum = ({ name, value }: { name: string; value: string }) => (
  <div>
    <dt>{name}</dt>
    <dd>{value}</dd>
  </div>
);

/** Who was in the party at the end, or is now. */
function Party({ of }: { of: Played | undefined }) {
  if (!of || of.heroes.length + of.henchmen.length === 0) return null;
  const own = of.heroes.filter((it) => !it.startsWith("Mercenary Hero"));
  const mercenaries = of.heroes.length - own.length;
  const heroes = [...(mercenaries > 0 ? [count(mercenaries, "mercenary hero", "mercenary heroes")] : []), ...own];
  const henchmen = of.henchmen.map(([profession, level]) => `${profession ?? "one"} of level ${level}`);
  return (
    <p className="told-party">
      <b>In the party: </b>
      {[...heroes, ...(henchmen.length > 0 ? [`${count(henchmen.length, "henchman", "henchmen")} (${henchmen.join(", ")})`] : [])].join(", ")}
    </p>
  );
}

function StepLine({ step: [, name, kind], played, isNext, maps }: { step: Step; played: Played | undefined; isNext: boolean; maps: ReadonlyMap<number, MapOf> }) {
  const line = (
    <>
      <span title={KINDS[kind]}>
        <Sign of={SIGNS[kind]} size={16} />
      </span>
      <b>{name}</b>
    </>
  );
  if (!played) {
    return (
      <li className={isNext ? "is-next" : "is-later"}>
        <div>
          {line}
          <i>{isNext && "Plays now"}</i>
        </div>
      </li>
    );
  }
  const map = maps.get(played.map);
  return (
    <li className={played.error === null ? undefined : "is-failed"}>
      <details>
        <summary>
          {line}
          {played.error !== null && <em className="wrong">Not finished</em>}
          {played.deaths > 0 && <em className="fair">Died {times(played.deaths).toLowerCase()}</em>}
          <i>Level {played.level}</i>
          <i>{clock(played.seconds)}</i>
        </summary>
        {played.error !== null && <p className="wrong">The party did not get through, and the story goes on as if it had. {reason(played.error)}</p>}
        <ol>
          {played.events.map((it, at) => (
            <li key={at}>
              <time>{clock(it[0])}</time>
              <EventText of={it} maps={maps} />
            </li>
          ))}
        </ol>
        <p className="quiet">
          Ended in {map ? nameOfMap(map) : `map ${played.map}`} with {count(played.skills, "skill")} on the bar, {amount(played.gold)} gold, and {amount(played.stored)} in the storage.
          {kind === "mission" && (
            <>
              {" "}
              <a href={linkTo("tours", slugOf(name))}>See the way of the mission</a>
            </>
          )}
        </p>
        <Party of={played} />
      </details>
    </li>
  );
}

/** "action 5 (Follow Raitahn Nem to the treasure) failed: the one to follow is dead or gone" */
function reason(text: string): string {
  const [, action, why] = /^action \d+ \((.*)\) failed: (.*)$/s.exec(text) ?? [];
  return `${capital(plain(action ? `${action}: ${why}` : text))}.`;
}

function EventText({ of: [, kind, what], maps }: { of: Event; maps: ReadonlyMap<number, MapOf> }) {
  const text = String(what);
  if (kind === "map") {
    const map = maps.get(Number(what));
    return map ? (
      <span>
        To <a href={linkTo("map-viewer", null, { map: map.slug })}>{nameOfMap(map)}</a>
      </span>
    ) : (
      <span>To map {text}</span>
    );
  }
  if (kind === "quest" || kind === "reward") {
    return (
      <span>
        {kind === "quest" ? "Took the quest " : "Got the reward for "}
        <a href={linkTo("quests", slugOf(text))}>{text}</a>
      </span>
    );
  }
  if (kind === "again") return <span className="fair">Begins the step again. {reason(text)}</span>;
  if (kind === "died") return <span className="bad">Your character died</span>;
  if (kind === "defeat") return <span className="bad">The whole party was dead</span>;
  if (kind === "level") return <span className="good">Level {text}</span>;
  return <span>{kind === "skill" ? `Learned ${text}` : text}</span>;
}
