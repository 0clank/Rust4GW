// A map from above that can be moved with a finger or the mouse and made larger: the ground of one map or of a whole continent, and marks on it.

import type { ComponentChildren, TargetedPointerEvent } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Outline } from "./data";
import { Icon } from "./ui";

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
    <g class={`dots is-${kind}`}>
      <path class="edge" d={path} />
      <path d={path} />
    </g>
  );
}

/** Its viewBox with north at the top. What is inside is drawn in the X and Y of the map. */
export function StillMap({ ground, children, label }: { ground: Outline; children?: ComponentChildren; label?: string }) {
  const { west, south, east, north } = ground;
  // Dots at the edge need some room
  const room = Math.max(east - west, north - south) * 0.03;
  return (
    <svg viewBox={`${west - room} ${-north - room} ${east - west + 2 * room} ${north - south + 2 * room}`} role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : true}>
      <g transform="scale(1 -1)">
        <path class="ground" d={ground.path} />
        {children}
      </g>
    </svg>
  );
}

interface View {
  /** The middle, in the X and Y of the map. */
  x: number;
  y: number;
  /** Pixels for each unit of the map. */
  scale: number;
}

export interface Place {
  /** Where something of the map is in the picture. */
  at: (x: number, y: number) => [left: number, top: number];
  /** What of the map is at a place in the picture. */
  from: (left: number, top: number) => [x: number, y: number];
  scale: number;
  width: number;
  height: number;
}

const STEP = 1.5;
/** How much larger than the whole map it can be shown. */
const LARGEST = 40;
/** Pixels that a finger may move in a click. */
const STILL = 6;

export function Board(props: {
  label: string;
  /** What is shown at first, and again with the last button. */
  area: Area;
  /** The whole map, if that is more. */
  all?: Area | undefined;
  /** Drawn in the X and Y of the map. It has to stay the same as long as nothing in it changes, so that moving is fast. */
  ground: ComponentChildren;
  /** Drawn in pixels over it, such as names. */
  marks?: (place: Place) => ComponentChildren;
  /** A click on the map, with the point below it and how many units of the map a pixel is. */
  press?: (x: number, y: number, unit: number) => void;
  /** A corner for buttons or an explanation. */
  children?: ComponentChildren;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<[width: number, height: number]>([0, 0]);
  const [view, setView] = useState<View | null>(null);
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
  const whole = useMemo<View>(() => ({ x: (west + east) / 2, y: (south + north) / 2, scale: fit(props.area) }), [west, south, east, north, width, height]);
  const smallest = Math.min(whole.scale, props.all ? fit(props.all) : Infinity) * 0.6;
  // Another map begins as a whole
  useEffect(() => setView(null), [west, south, east, north]);
  const { x, y, scale } = view ?? whole;

  const now = useRef({ x, y, scale, whole, smallest });
  now.current = { x, y, scale, whole, smallest };
  const move = (next: View) => {
    now.current = { ...now.current, ...next };
    setView(next);
  };
  /** Larger or smaller around a point of the picture. */
  const zoom = (by: number, left = width / 2, top = height / 2) => {
    const { x, y, scale, whole, smallest } = now.current;
    const next = Math.min(whole.scale * LARGEST, Math.max(smallest, scale * by));
    const [away, up] = [left - width / 2, height / 2 - top];
    move({ x: x + away / scale - away / next, y: y + up / scale - up / next, scale: next });
  };

  const zoomed = useRef(zoom);
  zoomed.current = zoom;
  useEffect(() => {
    const own = box.current!;
    // Preact would add it as one that cannot stop the page from scrolling
    const turn = (event: WheelEvent) => {
      event.preventDefault();
      const { left, top } = own.getBoundingClientRect();
      zoomed.current(Math.exp(-event.deltaY * (event.deltaMode === 1 ? 0.05 : 0.0016)), event.clientX - left, event.clientY - top);
    };
    own.addEventListener("wheel", turn, { passive: false });
    return () => own.removeEventListener("wheel", turn);
  }, []);

  const fingers = useRef(new Map<number, [x: number, y: number]>());
  const moved = useRef(0);
  const start = (event: TargetedPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || (event.target as Element).closest("button, a, input")) return;
    if (fingers.current.size === 0) moved.current = 0;
    fingers.current.set(event.pointerId, [event.clientX, event.clientY]);
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const drag = (event: TargetedPointerEvent<HTMLDivElement>) => {
    const all = fingers.current;
    const before = all.get(event.pointerId);
    if (!before) return;
    const next: [number, number] = [event.clientX, event.clientY];
    const other = [...all].find(([id]) => id !== event.pointerId)?.[1];
    const [right, down] = [next[0] - before[0], next[1] - before[1]];
    moved.current += Math.hypot(right, down);
    all.set(event.pointerId, next);
    const { x, y, scale } = now.current;
    // With two fingers each one does half of it
    const share = other ? 0.5 : 1;
    move({ x: x - (right * share) / scale, y: y + (down * share) / scale, scale });
    if (!other) return;
    const far = (from: [number, number]) => Math.max(10, Math.hypot(from[0] - other[0], from[1] - other[1]));
    const { left, top } = event.currentTarget.getBoundingClientRect();
    zoom(far(next) / far(before), (next[0] + other[0]) / 2 - left, (next[1] + other[1]) / 2 - top);
  };
  const end = (event: TargetedPointerEvent<HTMLDivElement>) => {
    if (!fingers.current.delete(event.pointerId) || event.type !== "pointerup" || fingers.current.size > 0 || moved.current > STILL) return;
    const { left, top } = event.currentTarget.getBoundingClientRect();
    const { x, y, scale } = now.current;
    props.press?.(x + (event.clientX - left - width / 2) / scale, y - (event.clientY - top - height / 2) / scale, 1 / scale);
  };

  const place: Place = {
    at: (east, north) => [width / 2 + (east - x) * scale, height / 2 - (north - y) * scale],
    from: (left, top) => [x + (left - width / 2) / scale, y - (top - height / 2) / scale],
    scale,
    width,
    height,
  };
  return (
    <div ref={box} class="board" role="group" aria-label={props.label} onPointerDown={start} onPointerMove={drag} onPointerUp={end} onPointerCancel={end}>
      {width > 0 && (
        <svg width={width} height={height} aria-hidden="true">
          <g transform={`translate(${width / 2 - x * scale} ${height / 2 + y * scale}) scale(${scale} ${-scale})`}>{props.ground}</g>
          {props.marks?.(place)}
        </svg>
      )}
      <div class="board-buttons">
        <button type="button" class="icon-only" aria-label="Larger" title="Larger" onClick={() => zoom(STEP)}>
          <Icon of="plus" />
        </button>
        <button type="button" class="icon-only" aria-label="Smaller" title="Smaller" onClick={() => zoom(1 / STEP)}>
          <Icon of="minus" />
        </button>
        <button type="button" class="icon-only" aria-label="All of it" title="All of it" onClick={() => setView(null)}>
          <Icon of="whole" />
        </button>
      </div>
      {props.children}
    </div>
  );
}
