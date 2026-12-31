// A map that can be moved with a finger or the mouse and made larger: the ground of one map or of a whole continent, and marks on it. One
// that knows its `land` can be seen from above and in 3D, with the same things on it. All of it is drawn by the browser of the visitor.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent as Pointed, type ReactNode } from "react";
import type { Aim } from "../cinema/director";
import type { Paint } from "../cinema/theatre";
import type { Door, Seen } from "../deep/view";
import { useDeep, type LandOf, type Opened, type Pilot } from "../deep/use";
import type { Outline } from "./data";
import { keep, readKept } from "./kept";
import { Icon, Sign } from "./ui";

/** A part of a map, in its X and Y. */
export interface Area {
  west: number;
  south: number;
  east: number;
  north: number;
}

export type Point = readonly [x: number, y: number];

/** The smallest area with all of these in it, or nothing. */
export function around(all: Iterable<Area>): Area | null {
  let area: Area | null = null;
  for (const it of all) {
    area = area
      ? { west: Math.min(area.west, it.west), south: Math.min(area.south, it.south), east: Math.max(area.east, it.east), north: Math.max(area.north, it.north) }
      : { west: it.west, south: it.south, east: it.east, north: it.north };
  }
  return area;
}

/** Points of the same size however large the map is: each one is a line without a length and with round ends. */
export const pathOfDots = (points: readonly Point[]) => points.map(([x, y]) => `M${Math.round(x)} ${Math.round(y)}h.1`).join("");

export function Dots({ at, kind = "foe" }: { at: readonly Point[]; kind?: string }) {
  const path = useMemo(() => pathOfDots(at), [at]);
  return (
    <g className={`dots is-${kind}`}>
      <path className="edge" d={path} />
      <path d={path} />
    </g>
  );
}

/** Many of the same kind: dots from above, and miniatures in 3D. `at` has to stay the same as long as nobody of them moves. */
export interface Crowd {
  at: readonly Point[];
  /** The color of `Dots`, "foe" without it. */
  kind?: string;
  /** Such as "#aabbcc", instead of the color of the kind. */
  color?: string | undefined;
  /** How they look in 3D. */
  profession?: string | null | undefined;
  boss?: boolean | undefined;
  /** From above, `marks` show them in another way. */
  isOnlyDeep?: boolean;
}

export const Crowds = ({ all }: { all: readonly Crowd[] }) =>
  all.filter((it) => !it.isOnlyDeep).map(({ at, kind = "foe", color }, index) => (
    <g key={index} style={color === undefined ? undefined : ({ "--dot": color } as CSSProperties)}>
      <Dots at={at} kind={color === undefined ? kind : "colored"} />
    </g>
  ));

/** Its viewBox with north at the top. What is inside is drawn in the X and Y of the map. */
export function StillMap({ ground, children, label }: { ground: Outline; children?: ReactNode; label?: string }) {
  const { west, south, east, north } = ground;
  // Dots at the edge need some room
  const room = Math.max(east - west, north - south) * 0.03;
  return (
    <svg viewBox={`${west - room} ${-north - room} ${east - west + 2 * room} ${north - south + 2 * room}`} role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : true}>
      <g transform="scale(1 -1)">
        <path className="ground" d={ground.path} />
        {children}
      </g>
    </svg>
  );
}

export interface Place {
  /** Where something of the map is in the picture. Without a `plane` it stands on the upper one of two bridges. */
  at: (x: number, y: number, plane?: number) => [left: number, top: number];
  /** What of the map is at a place in the picture. */
  from: (left: number, top: number) => [x: number, y: number];
  /** For the `d` of a path: a line that follows the ground. The points have to be the same list as long as the line is the same. */
  line: (points: readonly Point[]) => string;
  /** The same for a circle on the ground. */
  ring: (x: number, y: number, radius: number) => string;
  /** Pixels for each unit of the map, in 3D in the middle of the picture. */
  scale: number;
  width: number;
  height: number;
  isDeep: boolean;
}

const STEP = 1.5;
/** How much larger than the whole map it can be shown. */
const LARGEST = 40;
/** In 3D one can go so close that two heights of the land are so many pixels apart. */
const CLOSE = 230;
/** Pixels that a finger may move in a click. */
const STILL = 6;
/** How a map in 3D is seen at first, and what a click on a button turns. */
const [TILT, TURNS] = [0.9, Math.PI / 6];
const [LOWEST, STEEPEST] = [0.25, 1.5];
/** Turned for each pixel of the mouse. */
const EACH = 0.006;
/** Milliseconds from above to the side. */
const TIPS = 700;
/** Whether maps are shown in 3D is the same for all of them. */
const DEEP = "maps-in-3d";

const clamp = (it: number, least: number, most: number) => Math.min(most, Math.max(least, it));

/** One can not walk over a whole continent. */
const isMap = (key: LandOf["map"] | undefined) => typeof key === "number" || key?.startsWith("outpost-") === true;

/** The picture for an SVG. */
function addressOf(picture: Paint["picture"]): string {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [picture.width, picture.height];
  canvas.getContext("2d")!.drawImage(picture, 0, 0);
  return canvas.toDataURL();
}

function Painted({ area, picture, strength = 1 }: Paint) {
  const address = useMemo(() => addressOf(picture), [picture]);
  return <image href={address} width={area.east - area.west} height={area.north - area.south} transform={`translate(${area.west} ${area.north}) scale(1 -1)`} preserveAspectRatio="none" opacity={strength} />;
}

const NOBODY: readonly Crowd[] = [];

export interface BoardProps {
  label: string;
  /** What is shown at first, and again with the last button. */
  area: Area;
  /** The whole map, if that is more. */
  all?: Area | undefined;
  /** Drawn in the X and Y of the map, and only from above. It has to stay the same as long as nothing in it changes, so that moving is fast. */
  ground: ReactNode;
  /** With this the map can be seen in 3D. */
  land?: LandOf | undefined;
  /** Whether it begins in 3D. Without it, as the visitor had the last map. */
  isDeep?: boolean | undefined;
  /** Those who stand on the ground. The list has to stay the same as long as nothing in it changes. */
  crowds?: readonly Crowd[] | undefined;
  /** Doors that are closed or open, only seen in 3D. */
  doors?: readonly Door[] | undefined;
  /** A picture that lies on the ground, such as a heatmap. */
  paint?: Paint | null | undefined;
  /** Drawn in pixels over it, such as names. */
  marks?: (place: Place) => ReactNode;
  /** A click on the map, with the point below it and how many pixels away from the click another point is. */
  press?: (x: number, y: number, away: (at: Point) => number) => void;
  /** Told when the map is there in 3D, and with `null` when it is not any more. */
  opened?: ((view: Opened | null) => void) | undefined;
  /** Goes back to 2D in another way than this map does. Then the choice is not kept. */
  flat?: (() => void) | undefined;
  /** A corner for buttons or an explanation. */
  children?: ReactNode;
}

export function Board(props: BoardProps) {
  const { land, crowds = NOBODY, doors, paint } = props;
  const box = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<[width: number, height: number]>([0, 0]);
  const [seen, setSeen] = useState<Seen | null>(null);
  const [isWanted, want] = useState(() => props.isDeep ?? readKept(DEEP) === true);
  // Such as for a flight, which can begin at any time
  useEffect(() => {
    if (props.isDeep) want(true);
  }, [props.isDeep]);
  const deep = useDeep(isWanted && land ? land : null, stage, () => want(false));
  const view = deep.view;
  const isDeep = view !== null;
  const [width, height] = size;
  const { west, south, east, north } = props.area;

  useLayoutEffect(() => {
    const own = box.current!;
    const measure = () => setSize([own.clientWidth, own.clientHeight]);
    measure();
    const watcher = new ResizeObserver(measure);
    watcher.observe(own);
    return () => watcher.disconnect();
  }, []);

  const fit = ({ west, south, east, north }: Area) => Math.max(1e-6, Math.min(width / Math.max(1, east - west), height / Math.max(1, north - south)) * 0.92);
  const whole = useMemo<Seen>(() => ({ x: (west + east) / 2, y: (south + north) / 2, scale: fit(props.area), turn: 0, tilt: TILT }), [west, south, east, north, width, height]);
  const smallest = Math.min(whole.scale, props.all ? fit(props.all) : Infinity) * 0.6;
  const largest = view ? CLOSE / view.land.step : whole.scale * LARGEST;
  // Another map begins as a whole
  useEffect(() => setSeen(null), [west, south, east, north]);
  const own = seen ?? whole;

  const now = useRef({ ...own, whole, smallest, largest, view, width, height });
  now.current = { ...own, whole, smallest, largest, view, width, height };
  const show = (next: Seen) => {
    // Without the height that the one before may have had
    now.current = { ...now.current, z: undefined, ...next };
    setSeen(next);
  };

  // The map moves by itself: when it tips over, or because somebody leads it
  const frame = useRef(0);
  const pilot = useRef<Pilot | null>(null);
  const isFree = () => {
    cancelAnimationFrame(frame.current);
    const last = pilot.current;
    pilot.current = null;
    last?.taken?.();
  };
  const move = (next: Partial<Seen>) => {
    isFree();
    const { x, y, scale, turn, tilt, view } = now.current;
    const all = { x, y, scale, turn, tilt, ...next };
    if (view) {
      const { land } = view;
      [all.x, all.y] = [clamp(all.x, land.west, land.east), clamp(all.y, land.south, land.north)];
    }
    show(all);
  };
  useEffect(() => () => cancelAnimationFrame(frame.current), []);
  useLayoutEffect(() => {
    if (!view) return;
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
      const { x, y, scale, turn, tilt } = now.current;
      let from = 0;
      const tip = (time: number) => {
        from ||= time;
        const part = Math.min(1, (time - from) / TIPS);
        show({ x, y, scale, turn, tilt: STEEPEST + (tilt - STEEPEST) * part * part * (3 - 2 * part) });
        if (part < 1) frame.current = requestAnimationFrame(tip);
      };
      show({ x, y, scale, turn, tilt: STEEPEST });
      frame.current = requestAnimationFrame(tip);
    }
    const lead = (next: Pilot | null) => {
      cancelAnimationFrame(frame.current);
      pilot.current = next;
      const step = (time: number) => {
        if (pilot.current !== next || !next) return;
        const { at, reach, turn, tilt }: Aim = next.at(time);
        const { width, height } = now.current;
        show({ x: at[0], y: at[1], z: at[2], scale: Math.min(width, height * 1.3) / 2 / reach, turn, tilt });
        frame.current = requestAnimationFrame(step);
      };
      if (next) frame.current = requestAnimationFrame(step);
    };
    props.opened?.({ land: view.land, lead });
    return () => {
      cancelAnimationFrame(frame.current);
      pilot.current = null;
      props.opened?.(null);
    };
  }, [view]);

  /** Larger or smaller around a point of the picture. */
  const zoom = (by: number, left = width / 2, top = height / 2) => {
    const { x, y, scale, smallest, largest, view } = now.current;
    const next = clamp(scale * by, smallest, largest);
    if (view) {
      const [toX, toY] = view.zoomed([left, top], next / scale);
      return move({ x: toX, y: toY, scale: next });
    }
    const [away, up] = [left - width / 2, height / 2 - top];
    move({ x: x + away / scale - away / next, y: y + up / scale - up / next, scale: next });
  };
  const turn = (right: number, up = 0) => move({ turn: now.current.turn + right, tilt: clamp(now.current.tilt + up, LOWEST, STEEPEST) });
  const pan = (from: Point, to: Point, share = 1) => {
    const { x, y, scale, view } = now.current;
    const by: Point = [(to[0] - from[0]) * share, (to[1] - from[1]) * share];
    if (view) [now.current.x, now.current.y] = view.drawn(from, [from[0] + by[0], from[1] + by[1]]);
    else [now.current.x, now.current.y] = [x - by[0] / scale, y + by[1] / scale];
    move({});
    // The next finger of the same picture begins from here
    view?.look(now.current, width, height);
  };

  const zoomed = useRef(zoom);
  zoomed.current = zoom;
  useEffect(() => {
    const own = box.current!;
    // React would add it as one that cannot stop the page from scrolling
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const { left, top } = own.getBoundingClientRect();
      zoomed.current(Math.exp(-event.deltaY * (event.deltaMode === 1 ? 0.05 : 0.0016)), event.clientX - left, event.clientY - top);
    };
    own.addEventListener("wheel", wheel, { passive: false });
    return () => own.removeEventListener("wheel", wheel);
  }, []);

  const fingers = useRef(new Map<number, Point>());
  const moved = useRef(0);
  const isTurning = useRef(false);
  const placeIn = (event: Pointed<HTMLDivElement>): Point => {
    const { left, top } = event.currentTarget.getBoundingClientRect();
    return [event.clientX - left, event.clientY - top];
  };
  const start = (event: Pointed<HTMLDivElement>) => {
    const isSide = isDeep && (event.button === 2 || (event.button === 0 && event.shiftKey));
    if ((event.button !== 0 && !isSide) || (event.target as Element).closest("button, a, input")) return;
    if (fingers.current.size === 0) [moved.current, isTurning.current] = [0, isSide];
    fingers.current.set(event.pointerId, placeIn(event));
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const drag = (event: Pointed<HTMLDivElement>) => {
    const all = fingers.current;
    const before = all.get(event.pointerId);
    if (!before) return;
    const next = placeIn(event);
    const other = [...all].find(([id]) => id !== event.pointerId)?.[1];
    const [right, down] = [next[0] - before[0], next[1] - before[1]];
    moved.current += Math.hypot(right, down);
    all.set(event.pointerId, next);
    if (isTurning.current) return turn(right * EACH, down * EACH);
    if (!other) return pan(before, next);
    const far = (from: Point) => Math.max(10, Math.hypot(from[0] - other[0], from[1] - other[1]));
    const [left, top] = [(next[0] + other[0]) / 2, (next[1] + other[1]) / 2];
    if (isDeep) {
      // Two fingers turn it like a sheet of paper, and tip it when both go up or down
      const angle = (from: Point) => Math.atan2(from[1] - other[1], from[0] - other[0]);
      const by = angle(next) - angle(before);
      turn(-Math.atan2(Math.sin(by), Math.cos(by)), (down * EACH) / 2);
    }
    // With two fingers each one does half of it
    else pan(before, next, 0.5);
    zoom(far(next) / far(before), left, top);
  };
  const end = (event: Pointed<HTMLDivElement>) => {
    if (!fingers.current.delete(event.pointerId) || event.type !== "pointerup" || fingers.current.size > 0 || moved.current > STILL || event.button !== 0) return;
    const [left, top] = placeIn(event);
    props.press?.(...place.from(left, top), (at) => {
      const [x, y] = place.at(...at);
      return Math.hypot(x - left, y - top);
    });
  };

  const { x, y, scale } = own;
  const flat = (east: number, north: number): [number, number] => [width / 2 + (east - x) * scale, height / 2 - (north - y) * scale];
  const place: Place = view?.look(own, width, height) ?? {
    at: flat,
    from: (left, top) => [x + (left - width / 2) / scale, y - (top - height / 2) / scale],
    line: (points) => points.map(([x, y], at) => `${at === 0 ? "M" : "L"}${flat(x, y).map((it) => it.toFixed(1)).join(" ")}`).join(""),
    ring: (x, y, radius) => {
      const [[left, top], r] = [flat(x, y), radius * scale];
      return `M${left - r} ${top}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
    },
    scale,
    width,
    height,
    isDeep: false,
  };
  useLayoutEffect(() => {
    if (width > 0 && height > 0) view?.draw({ crowds, doors, paint });
  });
  /** On foot from the middle of the picture, looking the same way. From an exit while the whole map is shown. */
  const walk = () => {
    if (land) void import("../walk/open").then((it) => it.openWalk({ map: land.map, at: seen ? [x, y] : undefined, turn: seen?.turn }));
  };
  const choose = () => {
    isFree();
    if (isWanted && props.flat) return props.flat();
    want(!isWanted);
    keep(DEEP, !isWanted);
  };
  return (
    <div
      ref={box}
      className={isDeep ? "board is-deep" : "board"}
      role="group"
      aria-label={props.label}
      onPointerDown={start}
      onPointerMove={drag}
      onPointerUp={end}
      onPointerCancel={end}
      onContextMenu={(event) => isDeep && event.preventDefault()}
    >
      <div ref={stage} className="board-stage" />
      {width > 0 && (
        <svg width={width} height={height} aria-hidden="true">
          {!isDeep && (
            <g transform={`translate(${width / 2 - x * scale} ${height / 2 + y * scale}) scale(${scale} ${-scale})`}>
              {props.ground}
              {paint && <Painted {...paint} />}
              <Crowds all={crowds} />
            </g>
          )}
          {props.marks?.(place)}
        </svg>
      )}
      <div className="board-buttons">
        <button type="button" className="icon-only" aria-label="Larger" title="Larger" onClick={() => zoom(STEP)}>
          <Icon of="plus" />
        </button>
        <button type="button" className="icon-only" aria-label="Smaller" title="Smaller" onClick={() => zoom(1 / STEP)}>
          <Icon of="minus" />
        </button>
        <button type="button" className="icon-only" aria-label="All of it" title="All of it" onClick={() => (isFree(), setSeen(null))}>
          <Icon of="whole" />
        </button>
        {land && (
          <button type="button" className="icon-only board-deep" aria-pressed={isWanted} title={isWanted ? "From above, in 2D" : "In 3D, with its hills and walls"} onClick={choose}>
            {isWanted ? "2D" : "3D"}
          </button>
        )}
        {isDeep && isMap(land?.map) && (
          <button type="button" className="icon-only board-walk" aria-label="Walk there" title="Walk there on foot" onClick={walk}>
            <Sign of="walk" size={18} />
          </button>
        )}
      </div>
      {isDeep && (
        <div className="board-buttons board-turns">
          <button type="button" className="icon-only" aria-label="Turn to the left" title="Turn to the left (or draw with the right button)" onClick={() => turn(-TURNS)}>
            <Icon of="undo" />
          </button>
          <button type="button" className="icon-only" aria-label="Turn to the right" title="Turn to the right (or draw with the right button)" onClick={() => turn(TURNS)}>
            <Icon of="redo" />
          </button>
          <button type="button" className="icon-only" aria-label="Look from higher up" title="Look from higher up" onClick={() => turn(0, 0.25)}>
            <Icon of="up" />
          </button>
          <button type="button" className="icon-only" aria-label="Look more from the side" title="Look more from the side" onClick={() => turn(0, -0.25)}>
            <Icon of="down" />
          </button>
        </div>
      )}
      {deep.says && (
        <p className="board-says" role="status">
          {deep.says}
        </p>
      )}
      {props.children}
    </div>
  );
}

/** So high is a picture at least that somebody wants to see in 3D right away, such as for a flight. */
const TALL = 440;

/**
 * A small picture of a map among other things of a page. It stays still, so that the page can be scrolled over it, until it is shown in 3D.
 * `over` lies on both.
 */
export function Turnable({ children, over, isDeep: isWished, ...board }: Omit<BoardProps, "children" | "ground" | "flat"> & { children: ReactNode; over?: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  /** So high is the picture, so that nothing around it moves. `null` in 2D. */
  const [height, setHeight] = useState<number | null>(null);
  const isDeep = height !== null;
  useEffect(() => {
    if (isWished) setHeight(Math.max(TALL, box.current!.offsetHeight));
  }, [isWished]);
  useEffect(() => {
    // Only a part of it may be on the screen
    if (isWished && isDeep) box.current!.scrollIntoView({ block: "center" });
  }, [isWished, isDeep]);
  return (
    <div ref={box} className={isDeep ? "turnable is-deep" : "turnable"} style={isDeep ? { height } : undefined}>
      {isDeep ? <Board {...board} ground={null} isDeep flat={() => setHeight(null)} children={over} /> : children}
      {!isDeep && over}
      {!isDeep && board.land && (
        <button type="button" className="icon-only board-deep" title="In 3D, with its hills and walls" aria-label={`Show ${board.label} in 3D`} onClick={() => setHeight(Math.max(170, box.current!.offsetHeight))}>
          3D
        </button>
      )}
    </div>
  );
}

/** The whole ground of a map with some who stand on it. With `href` it is a link as long as it is in 2D. */
export function SmallMap({ map, ground, crowds, label, href }: { map: LandOf["map"]; ground: Outline; crowds: readonly Crowd[]; label: string; href?: string }) {
  const still = (
    <StillMap ground={ground} label={label}>
      <Crowds all={crowds} />
    </StillMap>
  );
  return (
    <Turnable label={label} area={ground} land={{ map, within: [ground.path] }} crowds={crowds}>
      {href ? <a href={href}>{still}</a> : still}
    </Turnable>
  );
}
