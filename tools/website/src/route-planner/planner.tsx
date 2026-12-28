// The route planner: somebody draws a way over a map, the simulation walks it many times, and what works can become a bot.

import { useEffect, useMemo, useRef, useState } from "react";
import { Field } from "../site/field";
import { useArrived } from "../site/arrived";
import { simulateHere } from "../build-editor/browser";
import { Clock } from "../build-editor/clock";
import type { Game } from "../build-editor/numbers";
import { simulate, type Line, type Run } from "../build-editor/runs";
import { lastTeam, savedTeams } from "../build-editor/store";
import { newTeam, type Mode, type Team } from "../build-editor/team";
import { useOutline } from "../database/details";
import { Bar, openMaps } from "../site/bar";
import type { Area } from "../site/board";
import { slugOf, type Entrance, type FoeOf, type MapOf } from "../site/data";
import type { Glyph } from "../site/glyphs";
import { loadFloor } from "../site/load";
import { linkTo, nameOfMap, readNow, remember, setAddress, setNow } from "../site/now";
import { Icon, Menu, Sign, Tabs, useNarrow } from "../site/ui";
import { count } from "../site/words";
import { Publish } from "../shared/publish";
import { examples, wayFrom } from "./examples";
import { Plan } from "./map";
import { gridOf, isGround, until, wayBetween, type Grid } from "./path";
import { usualRun } from "./result";
import { Panel, StepList } from "./steps";
import { forgetWay, keepOpen, keepPlayed, lastPlayed, linkOf, openWay, SAVED, savedWays, saveWay } from "./store";
import { Health, Verdict, type Played } from "./verdict";
import { drawn, placesOf, toBot, type Part, type Point, type Step, type Way } from "./way";

/** For one press of the button. */
const RUNS = 20;
/** So much of the map is seen beside the way. */
const BESIDE = 1_200;
/** A click this close to a foe means its group. */
const SNAP = 700;
/** How much faster than the game a run is shown. */
const FASTER = 8;
/** A walk to foes ends this far before them. They notice the player at about 1,000. */
const BEFORE_FOES = 1_500;
/** Steps back that "Undo" knows. */
const MOST_BACK = 100;
/** Way per second without anything that makes faster: https://wiki.guildwars.com/wiki/Movement_speed */
const SPEED = 288;

interface Props {
  maps: MapOf[];
  foes: FoeOf[];
  game: Game;
  link: Way | "broken" | null;
}

/** Maps with foes that the simulation can play, and an outpost to come from. */
const canPlan = (game: Game, map: MapOf | undefined): map is MapOf & { from: Entrance[] } =>
  map?.from !== undefined && game.facts.maps.some((it) => it.id === map.id && !it.farm && !it.isMission);

const emptyWay = (game: Game, map: MapOf & { from: Entrance[] }, mode: Mode): Way => ({
  name: "",
  map: map.id,
  mode,
  from: map.from[0]!.outpost,
  steps: [],
  isStill: false,
  team: lastTeam(game.basics) ?? newTeam(game.basics),
});

/** `/route-planner?map=ferndale&to=700,-16700` begins a way that leads there. */
function wished(): Point | null {
  const [, x, y] = /^(-?\d{1,6}),(-?\d{1,6})$/.exec(new URLSearchParams(location.search).get("to") ?? "") ?? [];
  setAddress({ to: null });
  return x && y ? [Number(x), Number(y)] : null;
}

export function RoutePlanner({ maps, foes, game, link }: Props) {
  const known = useMemo(() => examples(game, maps), []);
  /** Where the new way leads to, once the ground is known. */
  const to = useMemo(wished, []);
  const first = (): Way | null => {
    if (link !== null && link !== "broken" && canPlan(game, maps.find((it) => it.id === link.map))) return link;
    const { map: slug, mode } = readNow();
    const map = maps.find((it) => it.slug === slug);
    if (to && canPlan(game, map)) return emptyWay(game, map, mode);
    // Without a map, an example shows what this is
    if (!map) return known[0] ?? null;
    return canPlan(game, map) ? (openWay(game, map.id) ?? known.find((it) => it.map === map.id) ?? emptyWay(game, map, mode)) : null;
  };
  const [opened, setOpened] = useState(() => ({ way: first(), times: 0 }));
  const open = (way: Way | null) => setOpened((it) => ({ way, times: it.times + 1 }));
  const { way, times } = opened;
  const map = maps.find((it) => it.id === way?.map);
  if (way && canPlan(game, map)) {
    return <OnMap key={times} map={map} maps={maps} foes={foes} game={game} known={known} first={way} open={open} to={times === 0 ? to : null} isBroken={link === "broken" && times === 0} />;
  }
  const chosen = maps.find((it) => it.slug === readNow().map);
  const all = maps.filter((it) => canPlan(game, it)).sort((a, b) => a.name.localeCompare(b.name));
  return (
    <>
      <Bar
        at="route-planner"
        choose={(map, mode) => open(canPlan(game, map ?? undefined) ? (openWay(game, map!.id) ?? emptyWay(game, map as MapOf & { from: Entrance[] }, mode)) : null)}
      />
      <main className="pane no-way">
        <h1>Route planner</h1>
        <p>
          {chosen ? `On ${nameOfMap(chosen)} no way can be drawn yet, because nobody has recorded its foes or no outpost leads there. ` : ""}
          Choose a map, draw a way over it, and see whether your team survives it.
        </p>
        <button type="button" onClick={openMaps}>
          <Sign of="map" size={14} />
          Choose a map
        </button>
        <ul>
          {all.map((it) => (
            <li key={it.id}>
              <a href={linkTo("route-planner", null, { map: it.slug, mode: "hard" })}>{nameOfMap(it)}</a>
            </li>
          ))}
        </ul>
      </main>
    </>
  );
}

/** What a click on the map does. */
type Tool = "move" | "walk" | "pull" | "fight";
type Tab = "steps" | "map" | "result";

const TOOLS: [Tool, string, Glyph][] = [
  ["move", "Move", "hand"],
  ["walk", "Walk", "route"],
  ["pull", "Pull", "pull"],
  ["fight", "Fight", "swords"],
];

const HINTS: Record<Tool, string> = {
  move: "Click on a step to choose it, and pull its points to where you want them.",
  walk: "Click where you want to go. The way there goes around the walls.",
  pull: "Click on the foes that you want to pull.",
  fight: "Click on the foes that you want to fight.",
};

interface OnMapProps extends Omit<Props, "link"> {
  map: MapOf & { from: Entrance[] };
  known: Way[];
  first: Way;
  open: (way: Way | null) => void;
  to: Point | null;
  isBroken: boolean;
}

function OnMap({ map, maps, foes, game, known, first, open, to, isBroken }: OnMapProps) {
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("map");
  const [{ way, back }, setState] = useState<{ way: Way; back: Way[] }>({ way: first, back: [] });
  const [chosen, choose] = useState<number | null>(null);
  const [tool, setTool] = useState<Tool>(first.steps.length === 0 ? "walk" : "move");
  /** The next click with "Walk" begins a new step. */
  const [isNew, setNew] = useState(true);
  const [saved, setSaved] = useState(() => savedWays(game));
  const [isPublishing, setPublishing] = useState(false);
  useArrived(SAVED, () => setSaved(savedWays(game)));
  const [said, say] = useState(isBroken ? "This link is broken, so here is your own way." : "");
  const outline = useOutline(map.id, map.hasGround);
  const file = useRef<HTMLInputElement>(null);

  const edit = (next: Partial<Way>, isMore = false) =>
    setState(({ way, back }) => ({ way: { ...way, ...next }, back: isMore ? back : [...back, way].slice(-MOST_BACK) }));
  const undo = () => {
    setState(({ way, back }) => (back.length > 0 ? { way: back.at(-1)!, back: back.slice(0, -1) } : { way, back }));
    choose(null);
    setNew(true);
  };
  useEffect(() => {
    keepOpen(way);
    setNow({ map: map.slug, mode: way.mode });
    setAddress({ map: map.slug, mode: way.mode });
    document.title = `${way.name || map.name} - Route planner - Rust4GW`;
  }, [way]);
  useEffect(() => {
    if (said === "") return;
    const timer = setTimeout(() => say(""), 5_000);
    return () => clearTimeout(timer);
  }, [said]);
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const isField = (event.target as Element).closest("input, textarea, select");
      if (event.key.toLowerCase() !== "z" || !(event.ctrlKey || event.metaKey) || isField) return;
      event.preventDefault();
      undo();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);

  // The map

  const entrance = map.from.find((it) => it.outpost === way.from) ?? map.from[0]!;
  /** Where the simulation has put the party when it came from an outpost. */
  const [starts, setStarts] = useState<Record<number, Point>>({});
  const start = starts[entrance.outpost] ?? entrance.back;
  const stand = useMemo(() => {
    const id = way.mode === "hard" ? 1 : 0;
    const all = foes.flatMap((foe) => foe.spots.filter((it) => it[0] === map.id).map((spot) => ({ spot, name: foe.name })));
    const own = all.filter((it) => it.spot[1] === id);
    // The simulation takes those of the other mode as well if nobody has recorded this one
    return (own.length > 0 ? own : all).map(({ spot, name }) => ({ at: [spot[3], spot[4]] as Point, name }));
  }, [way.mode]);
  const dots = useMemo(() => stand.map((it) => it.at), [stand]);
  const area = useMemo<Area | null>(() => {
    if (!outline || first.steps.length === 0) return outline;
    const line = drawn(first.steps, start);
    const [xs, ys] = [line.map((it) => it[0]), line.map((it) => it[1])];
    return { west: Math.min(...xs) - BESIDE, east: Math.max(...xs) + BESIDE, south: Math.min(...ys) - BESIDE, north: Math.max(...ys) + BESIDE };
  }, [outline]);

  const [grid, setGrid] = useState<Grid | null>(null);
  useEffect(() => {
    let isGone = false;
    // Without it all walks are straight
    loadFloor(map.id).then((it) => !isGone && setGrid(gridOf(it)), () => say("The walls of this map could not be loaded, so walks go straight."));
    return () => void (isGone = true);
  }, []);
  /** Around the walls to a point. */
  const walkTo = (from: Point, to: Point): Point[] => {
    if (!grid) return [to];
    const found = wayBetween(grid, from, to);
    if (!found) say("There is no way on foot to this point, so the walk goes straight to it.");
    return found ?? [to];
  };
  useEffect(() => {
    if (!grid || !to || way.steps.length > 0) return;
    edit({ steps: [{ name: "", parts: [{ do: "walk", points: walkTo(start, to) }] }] });
    choose(0);
  }, [grid]);

  const setStep = (at: number, step: Step, isMore = false) => edit({ steps: way.steps.map((it, own) => (own === at ? step : it)) }, isMore);
  /** Behind the chosen step, or at the end. */
  const insert = (...parts: Part[]) => {
    const at = chosen === null ? way.steps.length : chosen + 1;
    edit({ steps: way.steps.toSpliced(at, 0, ...parts.map((part) => ({ name: "", parts: [part] }))) });
    choose(at + parts.length - 1);
  };
  /** Where the player is when the next step begins. */
  const here = (): Point => placesOf(way.steps, start)[chosen ?? way.steps.length - 1] ?? start;
  const put = (x: number, y: number) => {
    const at: Point = [Math.round(x), Math.round(y)];
    if (grid && !isGround(grid, at)) return say("Nobody can walk there.");
    if (tool === "walk") {
      const step = chosen === null ? undefined : way.steps[chosen];
      const last = step?.parts.at(-1);
      const points = walkTo(here(), at);
      if (!isNew && step && last?.do === "walk") setStep(chosen!, { ...step, parts: [...step.parts.slice(0, -1), { ...last, points: [...last.points, ...points] }] });
      else insert({ do: "walk", points });
      setNew(false);
      return;
    }
    const near = dots.map((it) => ({ it, away: Math.hypot(it[0] - x, it[1] - y) })).sort((a, b) => a.away - b.away)[0];
    const to: Point = near && near.away < SNAP ? [Math.round(near.it[0]), Math.round(near.it[1])] : at;
    // Both go straight to the foes, so the way there has to be walked before
    const from = here();
    const points = until(from, walkTo(from, to), BEFORE_FOES);
    const walk: Part[] = points.length > 0 ? [{ do: "walk", points }] : [];
    insert(...walk, { do: tool === "pull" ? "pull" : "fight", at: to, range: "earshot" });
  };
  const take = (next: Tool) => {
    setTool(next);
    setNew(true);
    say(HINTS[next]);
  };
  const actions: [string, Glyph, Part][] = [
    ["Skill", "spark", { do: "skill", who: 0, slot: Math.max(1, (way.team.members[0]?.skills.findIndex((it) => it !== 0) ?? 0) + 1) }],
    ["Wait", "clock", { do: "wait", seconds: 3 }],
    ["Loot", "bag", { do: "loot", rounds: 3 }],
  ];
  const doNow = (part: Part) => {
    insert(part);
    setNew(true);
    if (isNarrow) setTab("steps");
  };

  // Playing it

  const [played, setPlayed] = useState<Played | null>(null);
  const [progress, setProgress] = useState<{ done: number; of: number } | null>(null);
  const [failed, setFailed] = useState("");
  const [watched, setWatched] = useState<{ run: Run; clock: Clock } | null>(null);
  const running = useRef<AbortController | null>(null);
  useEffect(() => {
    void lastPlayed(game, map.id).then((last) => setPlayed((it) => it ?? last));
    return () => running.current?.abort();
  }, []);
  const sameAs = (one: Way, other: Way) => JSON.stringify({ ...one, name: "" }) === JSON.stringify({ ...other, name: "" });
  const isOld = useMemo(() => played !== null && !sameAs(played.way, way), [played, way]);
  const isPlaying = progress !== null;
  const tryIt = async () => {
    const stop = new AbortController();
    running.current = stop;
    const { bot, stepOf } = toBot(game, way, entrance);
    // The same way again gets other dice
    const seed = played && !isOld ? played.first + RUNS : 1;
    const runs: Run[] = [];
    setFailed("");
    setWatched(null);
    setProgress({ done: 0, of: RUNS });
    const hear = (line: Line) => {
      if (line.is === "failed") setFailed(line.error);
      if (line.is === "map") setStarts((it) => ({ ...it, [entrance.outpost]: line.start }));
      if (line.is !== "run") return;
      runs.push(line);
      const played = { way, stepOf, runs: runs.toSorted((a, b) => a.seed - b.seed), first: seed };
      setPlayed(played);
      void keepPlayed(played);
      setProgress({ done: runs.length, of: RUNS });
    };
    try {
      const team: Team = { ...way.team, map: way.map, farm: null, mode: way.mode };
      const play = game.facts.plays === "server" ? simulate : simulateHere;
      await play(game, team, { runs: RUNS, seed, bot }, hear, stop.signal);
      remember({ tool: "route-planner", title: way.name || `A way on ${map.name}`, note: `${nameOfMap(map)}, ${way.mode}`, link: linkTo("route-planner", null, { map: map.slug, mode: way.mode }) });
    } catch (error) {
      if (!stop.signal.aborted) setFailed(error instanceof Error ? error.message : String(error));
    }
    setProgress(null);
  };
  const watch = (run: Run) => {
    const clock = new Clock(Math.max(1, (run.looks.at.length - 1) * run.looks.every), 0, FASTER);
    setWatched({ run, clock });
    setTab("map");
    clock.toggle();
  };
  const leave = () => {
    watched?.clock.stop();
    setWatched(null);
  };
  const usual = useMemo(() => (played && !isOld ? usualRun(played.runs) : undefined), [played, isOld]);
  const time = usual ? usual.seconds : guess(way.steps, start);

  // Keeping it

  const name = way.name || `Way on ${map.name}`;
  const save = () => {
    const own = { ...way, name };
    if (!way.name) edit({ name });
    setSaved(saveWay(game, own));
    say(`"${name}" is saved in this browser.`);
  };
  const copy = async () => {
    const address = new URL(await linkOf(game, { ...way, name }, map.slug), location.href).href;
    await navigator.clipboard.writeText(address).then(
      () => say("The link is copied. Whoever opens it sees this way with your team."),
      () => prompt("Copy this link:", address),
    );
  };
  const makeBot = () => {
    const { bot } = toBot(game, { ...way, name }, entrance, Math.max(1, time / 60 + 0.5));
    const address = URL.createObjectURL(new Blob([`${JSON.stringify(bot, null, "\t")}\n`], { type: "application/json" }));
    const link = Object.assign(document.createElement("a"), { href: address, download: `${slugOf(name)}.json` });
    link.click();
    setTimeout(() => URL.revokeObjectURL(address), 10_000);
    say("Put the file into the folder conf/bots of Rust4GW, and press Reload in the window of the bots.");
  };
  const read = async (chosen: File) => {
    try {
      const own = wayFrom(game, maps, JSON.parse(await chosen.text()));
      if (!canPlan(game, maps.find((it) => it.id === own.map))) throw new Error("Nobody has recorded the foes of its map yet.");
      open(own);
    } catch (error) {
      say(error instanceof SyntaxError ? "This file is broken." : error instanceof Error ? error.message : String(error));
    }
  };
  const pick = (saved: string | null) => {
    const team = saved === null ? lastTeam(game.basics) : savedTeams(game.basics).find((it) => it.name === saved);
    if (!team) return;
    // Nobody can use a skill who is not there
    const isThere = (part: Part) => part.do !== "skill" || part.who < team.members.length;
    const steps = way.steps.map((it) => ({ ...it, parts: it.parts.filter(isThere) })).filter((it) => it.parts.length > 0);
    choose(null);
    edit({ team, steps });
  };

  const step = chosen === null ? undefined : way.steps[chosen];
  const tryButton = isPlaying ? (
    <button type="button" className="act" onClick={() => running.current?.abort()}>
      <Icon of="pause" />
      Stop, {progress.done} of {progress.of} done
    </button>
  ) : (
    <button type="button" className="act" disabled={way.steps.length === 0} onClick={() => void tryIt()}>
      <Sign of="play" size={14} />
      Try it {RUNS} times
    </button>
  );
  const botButton = (
    <button type="button" className={isNarrow ? "" : "act"} disabled={way.steps.length === 0} onClick={makeBot}>
      <Sign of="bot" size={16} />
      Make it a bot
    </button>
  );

  const shows = (own: Tab) => !isNarrow || tab === own;
  return (
    <>
      <Bar
        at="route-planner"
        choose={(next, mode) => {
          if (!next || next.id === map.id) return edit({ mode });
          setNow({ map: next.slug, mode });
          open(canPlan(game, next) ? (openWay(game, next.id) ?? known.find((it) => it.map === next.id) ?? emptyWay(game, next, mode)) : null);
        }}
        team={{ name: way.team.name || "Your team", pick }}
      />
      {isPublishing && <Publish kind="way" name={name} content={() => ({ ...way, name })} close={() => setPublishing(false)} />}
      <main className="planner">
        <div className="plan-top">
          <Field className="plan-name" aria-label="Name of the way" placeholder={name} value={way.name} maxLength={80} write={(text) => edit({ name: text.trim() })} />
          <Menu
            button={
              <>
                Open
                <Icon of="down" />
              </>
            }
          >
            <ul className="choices">
              <li>
                <button type="button" onClick={() => open({ ...emptyWay(game, map, way.mode), from: way.from, team: way.team })}>
                  New way on {map.name}
                </button>
              </li>
              {saved.map((it) => (
                <li key={`${it.map} ${it.name}`}>
                  <button type="button" onClick={() => open(it)}>
                    {it.name}
                    <small>{maps.find((one) => one.id === it.map)?.name}</small>
                  </button>
                  <button type="button" className="icon-only ghost" aria-label={`Delete ${it.name}`} title="Delete" onClick={() => setSaved(forgetWay(game, it))}>
                    <Icon of="close" />
                  </button>
                </li>
              ))}
              {known.map((it) => (
                <li key={it.name}>
                  <button type="button" onClick={() => open(it)}>
                    {it.name}
                    <small>Example, {maps.find((one) => one.id === it.map)?.name}</small>
                  </button>
                </li>
              ))}
              <li>
                <button type="button" onClick={() => file.current?.click()}>
                  The file of a bot
                </button>
              </li>
            </ul>
          </Menu>
          <input
            ref={file}
            type="file"
            accept=".json,application/json"
            hidden
            onChange={(event) => {
              const [chosen] = event.currentTarget.files ?? [];
              if (chosen) void read(chosen);
              event.currentTarget.value = "";
            }}
          />
          <button type="button" aria-label="Save" onClick={save}>
            <Sign of="save" size={15} />
            <span className="wide">Save</span>
          </button>
          <button type="button" aria-label="Copy link" onClick={() => void copy()}>
            <Sign of="link" size={15} />
            <span className="wide">Copy link</span>
          </button>
          <button type="button" aria-label="Share" title="Show this way to everybody" disabled={way.steps.length === 0} onClick={() => setPublishing(true)}>
            <Sign of="star" size={15} />
            <span className="wide">Share</span>
          </button>
          <button type="button" className="ghost" disabled={back.length === 0} title="Undo (Ctrl Z)" aria-label="Undo" onClick={undo}>
            <Icon of="undo" />
          </button>
          <span className="last wide">
            <button type="button" disabled={!usual} onClick={() => usual && watch(usual)}>
              <Sign of="play" size={13} />
              Watch a run
            </button>
            {tryButton}
          </span>
        </div>

        {shows("steps") && (
          <section className="pane way" aria-label="Your way">
            <div className="head">
              <h2>Your way</h2>
              <small>{way.steps.length === 0 ? "no steps yet" : `${count(way.steps.length, "step")}, about ${Math.round(time)} s`}</small>
            </div>
            <div className="way-from">
              <label>
                From
                <select aria-label="The outpost where it begins" value={way.from} onChange={(event) => edit({ from: Number(event.currentTarget.value) })}>
                  {map.from.map((it) => (
                    <option key={it.outpost} value={it.outpost}>
                      {it.name}
                    </option>
                  ))}
                </select>
              </label>
              {way.team.members.length > 1 && (
                <label className="check">
                  <input type="checkbox" checked={way.isStill} onChange={(event) => edit({ isStill: event.currentTarget.checked })} />
                  <span>Heroes only use skills in the steps</span>
                </label>
              )}
            </div>
            <div className="way-steps">
              <StepList
                game={game}
                way={way}
                start={entrance.name}
                chosen={chosen}
                choose={(at) => {
                  choose(at === chosen ? null : at);
                  setNew(true);
                }}
              />
              <div className="adds">
                {way.steps.length === 0 && <p className="quiet">Click on the map to walk there. Then pull or fight the foes, use skills and pick up the loot.</p>}
                <Menu
                  button={
                    <>
                      <Icon of="plus" />
                      Add a step{chosen === null ? "" : ` after ${chosen + 1}`}
                    </>
                  }
                >
                  <ul className="choices">
                    {TOOLS.slice(1).map(([key, name, sign]) => (
                      <li key={key}>
                        <button
                          type="button"
                          onClick={() => {
                            take(key);
                            setTab("map");
                          }}
                        >
                          <Sign of={sign} size={15} />
                          {name}, on the map
                        </button>
                      </li>
                    ))}
                    {MORE.concat(actions.map(([name, sign, part]) => [name, sign, () => part])).map(([name, sign, part]) => (
                      <li key={name}>
                        <button type="button" onClick={() => doNow(part(here()))}>
                          <Sign of={sign} size={15} />
                          {name}
                        </button>
                      </li>
                    ))}
                  </ul>
                </Menu>
              </div>
            </div>
            {step && chosen !== null && (
              <Panel
                key={chosen}
                game={game}
                way={way}
                at={chosen}
                start={entrance.name}
                change={(next) => setStep(chosen, next)}
                add={(part) => setStep(chosen, { ...step, parts: [...step.parts, part] })}
                remove={() => {
                  edit({ steps: way.steps.toSpliced(chosen, 1) });
                  choose(null);
                }}
                shift={(by) => {
                  edit({ steps: way.steps.toSpliced(chosen, 1).toSpliced(chosen + by, 0, step) });
                  choose(chosen + by);
                }}
              />
            )}
          </section>
        )}

        {shows("map") && (
          <div className="plan-map">
            <section className="pane" aria-label="Map">
              {outline && area ? (
                <Plan
                  label={`The way on ${map.name}`}
                  outline={outline}
                  area={area}
                  foes={dots}
                  steps={way.steps}
                  start={start}
                  chosen={chosen}
                  choose={(at) => {
                    choose(at);
                    setNew(true);
                  }}
                  put={tool === "move" || watched ? null : put}
                  move={(at, next, isFirst) => setStep(at, next, !isFirst)}
                  shown={usual}
                  watched={watched}
                />
              ) : (
                <p className="starting quiet">{map.hasGround ? "Loading the map" : "The ground of this map is not known."}</p>
              )}
              {!watched && (
                <div className="tools" role="group" aria-label="What a click on the map does">
                  {TOOLS.map(([key, name, sign]) => (
                    <button key={key} type="button" aria-pressed={key === tool} title={HINTS[key]} aria-label={name} onClick={() => take(key)}>
                      <Sign of={sign} size={16} />
                      <span>{name}</span>
                    </button>
                  ))}
                  {actions.map(([name, sign, part]) => (
                    <button key={name} type="button" aria-label={`Add a step: ${name}`} onClick={() => doNow(part)}>
                      <Sign of={sign} size={16} />
                      <span>{name}</span>
                    </button>
                  ))}
                </div>
              )}
            </section>
            {played && (!isOld || watched) && <Health played={played} watched={watched} close={leave} />}
          </div>
        )}

        {shows("result") && (
          <section className="pane result" aria-label="Does it work?">
            <div className="head">
              <h2>Does it work?</h2>
              {isPlaying && (
                <small className="last" role="status">
                  {progress.done} of {progress.of}
                </small>
              )}
            </div>
            <div className="result-body">
              {failed && <p className="bad">{failed}</p>}
              {played ? (
                <Verdict game={game} played={played} isOld={isOld} watch={watch} />
              ) : (
                <p className="quiet">
                  {isPlaying ? "The first runs are on their way." : `Press "Try it ${RUNS} times", and the simulation goes your way with ${way.team.name ? `"${way.team.name}"` : "your team"}.`}
                </p>
              )}
            </div>
            {!isNarrow && (
              <div className="go">
                {botButton}
                <p className="quiet">Saves a file that the bot on your PC can open.</p>
              </div>
            )}
          </section>
        )}
      </main>
      {isNarrow && (
        <div className="plan-bottom">
          <div>
            {tryButton}
            {botButton}
          </div>
          <Tabs tabs={[["steps", "Steps"], ["map", "Map"], ["result", played ? "Result" : "Does it work?"]]} at={tab} show={setTab} />
        </div>
      )}
      <p className={said ? "toast" : "toast is-gone"} role="status">
        {said}
      </p>
    </>
  );
}

/** Steps that are seldom needed. Some begin where the way has come to. */
const MORE: [string, Glyph, (at: Point) => Part][] = [
  ["Go among the foes", "swords", (at) => ({ do: "among", at, range: "area" })],
  ["The heroes stay here", "flag", (at) => ({ do: "stay", at })],
  ["The heroes come back", "flag", () => ({ do: "come" })],
  ["Open chests", "bag", () => ({ do: "chests" })],
];

/** Seconds, as long as nobody has played it. */
function guess(steps: readonly Step[], start: Point): number {
  const line = drawn(steps, start);
  const length = line.slice(1).reduce((sum, [x, y], at) => sum + Math.hypot(x - line[at]![0], y - line[at]![1]), 0);
  const waits = steps.flatMap((it) => it.parts).reduce((sum, it) => sum + (it.do === "wait" ? it.seconds : 0), 0);
  return length / SPEED + waits;
}
