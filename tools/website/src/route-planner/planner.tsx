// The route planner: somebody draws a way over a map and through its exits to the next ones, the simulation walks it many times, and what
// works is shared. Only admins can save it as a file for the bot.

import { useEffect, useMemo, useRef, useState } from "react";
import { Field } from "../site/field";
import { useArrived } from "../site/arrived";
import { simulateHere } from "../build-editor/browser";
import { Clock } from "../build-editor/clock";
import type { Game } from "../build-editor/numbers";
import { simulate, type Line, type Run } from "../build-editor/runs";
import { lastTeam, savedTeams } from "../build-editor/store";
import { newTeam, type Mode, type Team } from "../build-editor/team";
import { ALL_FARMED, FARMED, isFarmed } from "../community/farmed";
import { useOutline } from "../database/details";
import { OUTPOSTS } from "../map-viewer/outposts";
import { WAYS } from "../map-viewer/ways";
import { me } from "../account/me";
import { Bar, openMaps } from "../site/bar";
import { around, type Area } from "../site/board";
import { type Entrance, type FoeOf, type MapOf } from "../site/data";
import type { Glyph } from "../site/glyphs";
import { loadFloor } from "../site/load";
import { LoadingPart } from "../site/loading";
import { linkTo, nameOfMap, readNow, remember, setAddress, setNow } from "../site/now";
import { Icon, Menu, Sign, Tabs, useNarrow } from "../site/ui";
import { count, plain, whyOf } from "../site/words";
import { Publish } from "../shared/publish";
import { MakeBot } from "./bot";
import { changed, endOf, exitStep, placeBefore, placeFor } from "./change";
import { examples, wayFrom } from "./examples";
import { Plan, useWatchedLeg, type ExitTo } from "./map";
import { gridOf, isGround, until, wayBetween, type Grid } from "./path";
import { usualRun } from "./result";
import { Panel, StepList } from "./steps";
import { forgetWay, keepOpen, keepPlayed, lastPlayed, linkOf, openWay, SAVED, savedWays, saveWay } from "./store";
import { Health, Verdict, type Played } from "./verdict";
import { drawn, exitOf, legsOf, MOST_LEGS, secondsOf, toBot, type Leg, type Part, type Point, type Step, type Way } from "./way";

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

interface Props {
  maps: MapOf[];
  foes: FoeOf[];
  game: Game;
  link: Way | "broken" | null;
}

/** Maps with foes that the simulation can play. */
const canPlay = (game: Game, map: number) => game.facts.maps.some((it) => it.id === map && !it.farm && !it.isMission);
/** Those of them with an outpost to come from. */
const canPlan = (game: Game, map: MapOf | undefined): map is MapOf & { from: Entrance[] } => map?.from !== undefined && canPlay(game, map.id);

/** The exits of a map that a way can go through. Nobody has to fight in an outpost, and without its ground no map can be shown. */
const exitsOf = (map: number, maps: readonly MapOf[]): ExitTo[] =>
  (WAYS.get(map) ?? []).flatMap(({ to, x, y }) => {
    const next = maps.find((it) => it.id === to);
    return next?.hasGround && !OUTPOSTS.has(to) ? [{ at: [x, y], map: to, name: nameOfMap(next) }] : [];
  });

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
  const [chosen, setChosen] = useState<number | null>(null);
  /** Which of the maps of the way was chosen: 0 is the first one. */
  const [openLeg, setOpenLeg] = useState(0);
  const [tool, setTool] = useState<Tool>(first.steps.length === 0 ? "walk" : "move");
  /** The next click with "Walk" begins a new step. */
  const [isNew, setNew] = useState(true);
  const [saved, setSaved] = useState(() => savedWays(game));
  const [isPublishing, setPublishing] = useState(false);
  useArrived(SAVED, () => setSaved(savedWays(game)));
  const [said, say] = useState(isBroken ? "This link is broken, so here is your own way." : "");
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

  // The maps

  const nameOf = (id: number) => {
    const own = maps.find((it) => it.id === id);
    return own ? nameOfMap(own) : `map ${id}`;
  };
  const [watched, setWatched] = useState<{ run: Run; clock: Clock } | null>(null);
  const watchedLeg = useWatchedLeg(watched);
  const legs = useMemo(() => legsOf(way), [way.map, way.steps]);
  const at = Math.min(watched ? watchedLeg : openLeg, legs.length - 1);
  /** The one that is shown. */
  const leg = legs[at]!;
  const legWith = (step: number) => legs.findLastIndex((it) => it.first <= step);
  const choose = (step: number | null) => {
    setChosen(step);
    if (step !== null) setOpenLeg(legWith(step));
  };
  const showLeg = (next: number) => {
    if (watched) {
      const [came] = watched.run.maps[next] ?? [];
      return came === undefined ? say("This run did not come so far.") : watched.clock.set(came);
    }
    setOpenLeg(next);
    setChosen(null);
    setNew(true);
  };
  const outline = useOutline(leg.map, maps.find((it) => it.id === leg.map)?.hasGround);
  const exits = useMemo(() => exitsOf(leg.map, maps), [leg.map]);
  const canLeave = endOf(leg) === leg.first + leg.steps.length;

  const entrance = map.from.find((it) => it.outpost === way.from) ?? map.from[0]!;
  /** Where the simulation has put the party when it came from an outpost. */
  const [starts, setStarts] = useState<Record<number, Point>>({});
  const startOf = (leg: Leg): Point => leg.start ?? starts[entrance.outpost] ?? entrance.back;
  const start = startOf(leg);
  const stand = useMemo(() => {
    const id = way.mode === "hard" ? 1 : 0;
    const all = foes.flatMap((foe) => foe.spots.filter((it) => it[0] === leg.map).map((spot) => ({ spot, name: foe.name })));
    const own = all.filter((it) => it.spot[1] === id);
    // The simulation takes those of the other mode as well if nobody has recorded this one
    return (own.length > 0 ? own : all).map(({ spot, name }) => ({ at: [spot[3], spot[4]] as Point, name }));
  }, [way.mode, leg.map]);
  const dots = useMemo(() => stand.map((it) => it.at), [stand]);
  const area = useMemo<Area | null>(() => {
    if (!outline) return null;
    // Exits lie at the edge
    if (leg.steps.length === 0) return around([outline, ...exits.map(({ at: [x, y] }) => ({ west: x, east: x, south: y, north: y }))]);
    const line = drawn(leg.steps, start);
    const [xs, ys] = [line.map((it) => it[0]), line.map((it) => it[1])];
    return { west: Math.min(...xs) - BESIDE, east: Math.max(...xs) + BESIDE, south: Math.min(...ys) - BESIDE, north: Math.max(...ys) + BESIDE };
  }, [outline, at]);

  const [grids, setGrids] = useState<Partial<Record<number, Grid>>>({});
  const grid = grids[leg.map];
  useEffect(() => {
    if (grid) return;
    let isGone = false;
    // Without it all walks are straight
    loadFloor(leg.map).then(
      (it) => !isGone && setGrids((all) => ({ ...all, [leg.map]: gridOf(it) })),
      () => !isGone && say("The walls of this map could not be loaded, so walks go straight."),
    );
    return () => void (isGone = true);
  }, [leg.map]);
  /** Around the walls of a map to a point. */
  const walkTo = (from: Point, to: Point, map = leg.map): Point[] => {
    const grid = grids[map];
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

  /** Other steps for one of the maps. */
  const setSteps = (leg: Leg, steps: Step[]) => edit({ steps: changed(way.steps, leg, steps, startOf(leg), (from, to) => walkTo(from, to, leg.map)) });
  const setStep = (at: number, step: Step) => {
    const own = legs[legWith(at)]!;
    setSteps(own, own.steps.with(at - own.first, step));
  };
  const next = placeFor(leg, chosen);
  const insert = (...parts: Part[]) => {
    setSteps(leg, leg.steps.toSpliced(next - leg.first, 0, ...parts.map((part) => ({ name: "", parts: [part] }))));
    choose(next + parts.length - 1);
  };
  /** Where the player is when the next step begins. */
  const here = () => placeBefore(leg, next, start);
  const leaveBy = (exit: ExitTo) => {
    if (legs.length >= MOST_LEGS) return say(`A way can go over ${MOST_LEGS} maps at most.`);
    edit({ steps: [...way.steps, exitStep(placeBefore(leg, endOf(leg), start), exit, walkTo)] });
    setOpenLeg(legs.length);
    setChosen(null);
    setTool("walk");
    setNew(true);
    say(`Your way goes on in ${exit.name}. ${canPlay(game, exit.map) ? HINTS.walk : "Nobody has recorded its foes yet, so this way can be shared, but not tried."}`);
  };
  const remove = (at: number) => {
    const own = legs[legWith(at)]!;
    const exit = exitOf(way.steps[at]!);
    if (exit) {
      // The way does not come to the other maps any more
      edit({ steps: way.steps.slice(0, at) });
      if (at + 1 < way.steps.length) say(`The steps behind the exit to ${nameOf(exit.map)} are gone too. Undo brings them back.`);
    } else setSteps(own, own.steps.toSpliced(at - own.first, 1));
    setChosen(null);
  };
  const put = (x: number, y: number) => {
    const at: Point = [Math.round(x), Math.round(y)];
    if (grid && !isGround(grid, at)) return say("Nobody can walk there.");
    if (tool === "walk") {
      const step = chosen === null ? undefined : way.steps[chosen];
      const last = step?.parts.at(-1);
      const points = walkTo(here(), at);
      if (!isNew && step && last?.do === "walk" && next === chosen! + 1) setStep(chosen!, { ...step, parts: [...step.parts.slice(0, -1), { ...last, points: [...last.points, ...points] }] });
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
  const running = useRef<AbortController | null>(null);
  useEffect(() => {
    void lastPlayed(game, map.id).then((last) => setPlayed((it) => it ?? last));
    return () => running.current?.abort();
  }, []);
  const sameAs = (one: Way, other: Way) => JSON.stringify({ ...one, name: "" }) === JSON.stringify({ ...other, name: "" });
  const isOld = useMemo(() => played !== null && !sameAs(played.way, way), [played, way]);
  const isPlaying = progress !== null;
  const tryIt = async () => {
    const others = [...new Set(legs.map((it) => it.map))].filter((it) => it !== way.map);
    const unknown = others.find((it) => !canPlay(game, it));
    if (unknown !== undefined) {
      const why = `Nobody has recorded the foes of ${nameOf(unknown)} yet, so the simulation cannot play this way. You can still share it.`;
      setFailed(why);
      return say(why);
    }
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
      if (line.is === "failed") setFailed(plain(line.error));
      if (line.is === "map" && line.id === way.map) setStarts((it) => ({ ...it, [entrance.outpost]: line.start }));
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
      await play(game, team, { runs: RUNS, seed, bot, others }, hear, stop.signal);
      remember({ tool: "route-planner", title: way.name || `A way on ${map.name}`, note: `${nameOfMap(map)}, ${way.mode}`, link: linkTo("route-planner", null, { map: map.slug, mode: way.mode }) });
    } catch (error) {
      if (!stop.signal.aborted) setFailed(whyOf(error));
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
    setOpenLeg(at);
    setWatched(null);
  };
  const usual = useMemo(() => (played && !isOld ? usualRun(played.runs) : undefined), [played, isOld]);
  const time = usual ? usual.seconds : secondsOf(way, startOf(legs[0]!));

  // Keeping it

  const name = way.name || (legs.length > 1 ? `Way from ${map.name} to ${nameOf(legs.at(-1)!.map)}` : `Way on ${map.name}`);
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
  const shareButton = (
    <button type="button" className={isNarrow ? "" : "act"} title="Show this way to everybody" disabled={way.steps.length === 0} onClick={() => setPublishing(true)}>
      <Sign of="star" size={16} />
      Share it
    </button>
  );
  const isAdmin = me().user?.isAdmin === true;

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
      {isPublishing && (
        <Publish
          kind="way"
          name={name}
          content={() => ({ ...way, name })}
          more={
            <label className="choose">
              <span>What to farm with it</span>
              <select value={way.gives ?? ""} onChange={({ currentTarget: { value } }) => edit({ gives: isFarmed(value) ? value : undefined }, true)}>
                <option value="">Something else</option>
                {ALL_FARMED.map((it) => (
                  <option key={it} value={it}>
                    {FARMED[it].name}
                  </option>
                ))}
              </select>
            </label>
          }
          close={() => setPublishing(false)}
        />
      )}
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
              {isAdmin && (
                <li>
                  <button type="button" onClick={() => file.current?.click()}>
                    A file from your PC
                  </button>
                </li>
              )}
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
              <small>{way.steps.length === 0 ? "no steps yet" : `${count(way.steps.length, "step")}${legs.length > 1 ? ` on ${legs.length} maps` : ""}, about ${Math.round(time)} s`}</small>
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
                nameOf={nameOf}
                chosen={chosen}
                choose={(at) => {
                  choose(at === chosen ? null : at);
                  setNew(true);
                }}
                leg={at}
                show={showLeg}
              />
              <div className="adds">
                {way.steps.length === 0 && <p className="quiet">Click on the map to walk there. Then pull or fight the foes, use skills and pick up the loot.</p>}
                <Menu
                  button={
                    <>
                      <Icon of="plus" />
                      Add a step{chosen !== null && next > leg.first ? ` after ${next}` : legs.length > 1 ? ` on ${nameOf(leg.map)}` : ""}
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
                    {canLeave &&
                      exits.map((exit) => (
                        <li key={exit.at.join()}>
                          <button type="button" onClick={() => (leaveBy(exit), setTab("map"))}>
                            <Sign of="right" size={15} />
                            Go to {exit.name}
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
                nameOf={nameOf}
                change={(next) => setStep(chosen, next)}
                add={(part) => setStep(chosen, { ...step, parts: step.parts.toSpliced(exitOf(step) ? -1 : step.parts.length, 0, part) })}
                remove={() => remove(chosen)}
                shift={(by) => {
                  const own = legs[legWith(chosen)]!;
                  const place = chosen - own.first;
                  setSteps(own, own.steps.toSpliced(place, 1).toSpliced(place + by, 0, step));
                  choose(chosen + by);
                }}
              />
            )}
          </section>
        )}

        {shows("map") && (
          <div className="plan-map">
            <section className="pane" aria-label="Map">
              {legs.length > 1 && (
                <div className="way-maps" role="group" aria-label="The maps of the way">
                  {legs.map((it, own) => (
                    <button key={own} type="button" aria-pressed={own === at} onClick={() => showLeg(own)}>
                      {nameOf(it.map)}
                    </button>
                  ))}
                </div>
              )}
              <div className="plan-board">
                {outline && area ? (
                  <Plan
                    key={at}
                    map={leg.map}
                    label={`The way on ${nameOf(leg.map)}`}
                    outline={outline}
                    area={area}
                    foes={dots}
                    steps={leg.steps}
                    first={leg.first}
                    start={start}
                    exits={exits}
                    leave={leaveBy}
                    leg={at}
                    chosen={chosen}
                    choose={(at) => {
                      choose(at);
                      setNew(true);
                    }}
                    put={tool === "move" || watched ? null : put}
                    move={(at, next, isFirst) => edit({ steps: way.steps.with(at, next) }, !isFirst)}
                    shown={usual}
                    watched={watched}
                  />
                ) : (
                  <LoadingPart what="Loading the map" isBig />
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
              </div>
            </section>
            {played && (!isOld || watched) && <Health played={played} watched={watched} close={leave} nameOf={nameOf} />}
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
            {(!isNarrow || isAdmin) && (
              <div className="go">
                {!isNarrow && shareButton}
                {!isNarrow && <p className="quiet">Others can rate it, and try it with their own team.</p>}
                <MakeBot game={game} way={{ ...way, name }} entrance={entrance} seconds={time} said={say} />
              </div>
            )}
          </section>
        )}
      </main>
      {isNarrow && (
        <div className="plan-bottom">
          <div>
            {tryButton}
            {shareButton}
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
