// A map on foot, over the whole window or as a page: the picture of walker.ts, and around it the compass, who stands beside the walker, the
// exits, and buttons for those without a keyboard.

import "./style.css";
import { useCallback, useEffect, useRef, useState, type PointerEvent } from "react";
import type { Land } from "../cinema/land";
import { loadLand, type LandKey } from "../deep/lands";
import type { Point } from "../site/board";
import { outpostGround, type MapOf, type Outline } from "../site/data";
import { load, loadOutline } from "../site/load";
import { linkTo, nameOfMap, readNow } from "../site/now";
import { Sign } from "../site/ui";
import { whyOf } from "../site/words";
import { exitsOf, peopleOn, type Exit, type Person } from "./people";
import { HURRY, Walker, type Told } from "./walker";

/** Where somebody goes on foot. */
export interface Start {
  /** The number of the map, or the key of its land. */
  map: LandKey;
  at?: Point | undefined;
  turn?: number | undefined;
  isExit?: boolean | undefined;
}

interface Here {
  map: MapOf;
  land: Land;
  outline: Outline;
  people: Person[];
  exits: Exit[];
}

const numberOf = (key: LandKey) => Number(String(key).replace("outpost-", ""));

async function read({ map: key }: Start, told: (words: string) => void): Promise<Here> {
  const id = numberOf(key);
  const mode = readNow().mode;
  const land = loadLand(key, ({ done, total }) => total && told(`Loading the land… ${Math.round((100 * done) / total)}%`));
  const [own, outline, { maps }, { foes }, { npcs }] = await Promise.all([land, loadOutline(typeof key === "number" ? key : outpostGround(id)), load("maps"), load("foes"), load("npcs")]);
  const all = new Map(maps.map((it) => [it.id, it]));
  const map = all.get(id);
  if (!map) throw new Error("There is no such map.");
  own.within = outline.walked ? [outline.path, outline.walked] : [outline.path];
  return { map, land: own, outline, people: peopleOn(id, foes, npcs, mode), exits: exitsOf(id, all) };
}

/** Of a mission that has an own outpost, an exit leads to the outpost. */
async function behind({ to, there }: Exit): Promise<Start> {
  const { maps } = await load("maps");
  if (maps.find((it) => it.id === to)?.what?.startsWith("mission")) {
    const key = outpostGround(to);
    const isThere = await loadLand(key).then(() => true, () => false);
    if (isThere) return { map: key, at: there, isExit: true };
  }
  return { map: to, at: there, isExit: true };
}

/** The address of a place on foot. */
export const linkToWalk = (map: MapOf, { x, y, turn }: Pick<Told, "x" | "y" | "turn">) => linkTo("walk", null, { map: map.slug, at: `${x},${y}`, turn: String(Math.round((turn * 180) / Math.PI)) });

interface WalkProps {
  start: Start;
  /** Back to where one was. Without it, there is no button for that. */
  close?: (() => void) | undefined;
  /** Told when the walker goes to another map. */
  went?: ((map: MapOf) => void) | undefined;
}

export function Walk({ start, close, went }: WalkProps) {
  const [stage, names, compass] = [useRef<HTMLCanvasElement>(null), useRef<HTMLCanvasElement>(null), useRef<HTMLCanvasElement>(null)];
  const [from, setFrom] = useState(start);
  const [here, setHere] = useState<Here | null>(null);
  const [says, say] = useState("Loading the land…");
  const [walker, setWalker] = useState<Walker | null>(null);
  const [told, tell] = useState<Told | null>(null);
  const [isFast, setFast] = useState(false);
  const [isCopied, setCopied] = useState(false);
  useEffect(() => setFrom(start), [start]);

  useEffect(() => {
    let isGone = false;
    say("Loading the land…");
    read(from, (words) => !isGone && say(words)).then(
      (it) => {
        if (!isGone) setHere(it);
      },
      (error: unknown) => !isGone && say(`One cannot go there: ${whyOf(error)}`),
    );
    return () => void (isGone = true);
  }, [from]);

  useEffect(() => {
    if (!here) return;
    let made: Walker;
    try {
      const { land, outline, people, exits } = here;
      made = new Walker({ land, ground: outline.path, people, exits, at: from.at, turn: from.turn, isExit: from.isExit }, stage.current!, names.current!, compass.current!, "ranger", tell);
    } catch (error) {
      return say(`There is no 3D here: ${whyOf(error)}`);
    }
    made.isHurrying = isFast;
    setWalker(made);
    say("");
    return () => {
      made.close();
      setWalker(null);
      tell(null);
    };
  }, [here]);

  const leave = useCallback((exit: Exit) => {
    say(`On the way to ${exit.name}…`);
    void behind(exit).then((next) => {
      setHere(null);
      setFrom(next);
    });
  }, []);
  useEffect(() => {
    if (here) went?.(here.map);
  }, [here]);
  const hurry = () => {
    if (walker) walker.isHurrying = !isFast;
    setFast(!isFast);
  };
  const keys = useRef((_event: KeyboardEvent) => {});
  keys.current = (event) => {
    if ((event.target as Element | null)?.closest?.("input, select, textarea")) return;
    if (event.key === "Escape") close?.();
    else if (event.key === "Enter" && told?.exit && !(event.target as Element | null)?.closest?.("a, button")) leave(told.exit);
  };
  useEffect(() => {
    const press = (event: KeyboardEvent) => keys.current(event);
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);
  const copy = () => {
    if (!here || !told) return;
    void navigator.clipboard.writeText(new URL(linkToWalk(here.map, told), location.href).href).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 1_600);
    });
  };

  const person = told?.person;
  return (
    <div className="walk">
      {/* A canvas whose picture was given back cannot be used again */}
      <canvas key={`${from.map} ${from.at?.join(" ")}`} ref={stage} className="walk-land" aria-label={here ? `${nameOfMap(here.map)} on foot` : "A map on foot"} />
      <canvas ref={names} className="walk-names" aria-hidden="true" />
      <header className="walk-top">
        {close && (
          <button type="button" className="icon-only" aria-label="Back to the map" title="Back to the map (Esc)" onClick={close}>
            <Sign of="close" />
          </button>
        )}
        {here && (
          <p>
            <b>{nameOfMap(here.map)}</b>
            {told && <span>{`${told.x}, ${told.y}`}</span>}
          </p>
        )}
        {walker && (
          <>
            <button type="button" aria-pressed={isFast} title={`${HURRY} times as fast as in the game (Shift)`} onClick={hurry}>
              Faster
            </button>
            <button type="button" title="A link to this place" onClick={copy}>
              <Sign of="link" />
              {isCopied ? "Copied" : "Copy link"}
            </button>
          </>
        )}
      </header>
      <canvas ref={compass} className="walk-compass" aria-hidden="true" hidden={!walker} />
      {walker && (
        <div className="walk-zoom">
          <button type="button" className="icon-only" aria-label="Closer" title="Closer (or scroll)" onClick={() => walker.zoom(1 / 1.35)}>
            <Sign of="plus" />
          </button>
          <button type="button" className="icon-only" aria-label="Farther away" title="Farther away (or scroll)" onClick={() => walker.zoom(1.35)}>
            <Sign of="minus" />
          </button>
        </div>
      )}
      <div className="walk-bottom">
        {told?.exit && (
          <button type="button" className="act" onClick={() => leave(told.exit!)}>
            {`Go to ${told.exit.name}`}
            <kbd>Enter</kbd>
          </button>
        )}
        {person && (
          <a className={person.isFoe ? "walk-person is-foe" : "walk-person"} href={person.link} target="_blank" rel="noreferrer">
            <b>{person.name}</b>
            <span>{person.words}</span>
            <Sign of="right" size={14} />
          </a>
        )}
        {walker && (
          <p className="walk-keys">
            <kbd>W</kbd>
            <kbd>A</kbd>
            <kbd>S</kbd>
            <kbd>D</kbd> walk, <kbd>Shift</kbd> faster, drag to look around, click to go there
          </p>
        )}
      </div>
      {walker && <Stick lead={(it) => walker.lead(it)} />}
      {says && (
        <p className="walk-says" role="status">
          {says}
        </p>
      )}
    </div>
  );
}

/** So far a thumb moves for the full speed, in pixels. */
const FULL = 42;

/** For a thumb, only on screens that one touches. */
function Stick({ lead }: { lead: (stick: Point) => void }) {
  const [at, setAt] = useState<Point | null>(null);
  const move = (event: PointerEvent<HTMLDivElement>) => {
    const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
    const [right, down] = [event.clientX - left - width / 2, event.clientY - top - height / 2];
    const less = Math.min(1, FULL / Math.max(1, Math.hypot(right, down)));
    setAt([right * less, down * less]);
    lead([(right * less) / FULL, (-down * less) / FULL]);
  };
  const end = () => {
    setAt(null);
    lead([0, 0]);
  };
  return (
    <div
      className="walk-stick"
      role="group"
      aria-label="Walk"
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        move(event);
      }}
      onPointerMove={(event) => at && move(event)}
      onPointerUp={end}
      onPointerCancel={end}
    >
      <span style={at ? { transform: `translate(${at[0]}px, ${at[1]}px)` } : undefined} />
    </div>
  );
}
