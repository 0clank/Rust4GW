// The map of a run: the ground, the way of the party, the foes, and who died where, at the time of the replay.

import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent as Pointed } from "react";
import { useNow, type Clock } from "./clock";
import type { Game } from "./numbers";
import { outlineOf } from "./outline";
import { clock as timeOf, count, type Death, type Fight, type Foe, type Ground as Shape, isKilledByFoes, placeOf, type Run } from "./runs";
import type { Team } from "./team";
import { Icon } from "./ui";

const WIDTH = 1_000;
const EDGE = 24;
const CLOSEST = 60;
/** So much of the ground is seen beside the way of a farm. */
const BESIDE = 600;

type Place = [x: number, y: number];
/** What is seen of the map. */
interface View {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The ground that one can walk on, and where it ends. It is drawn again only when something else is seen of it. */
const Land = memo(function Land({ ground, view, at }: { ground: Shape; view: View; at: (place: Place) => Place }) {
  const { pieces, edges } = useMemo(() => {
    const to = (x: number, y: number) => at([x, y]).map((it) => it.toFixed(2)).join(" ");
    return {
      pieces: ground.pieces
        .map(([top, topLeft, topRight, bottom, bottomLeft, bottomRight]) => {
          return `M${to(topLeft, top)}L${to(topRight, top)} ${to(bottomRight, bottom)} ${to(bottomLeft, bottom)}Z`;
        })
        .join(""),
      edges: outlineOf(ground.pieces).map(({ x1, y1, x2, y2 }) => `M${to(x1, y1)}L${to(x2, y2)}`).join(""),
    };
  }, [ground, at]);
  return (
    <svg className="land" viewBox={`${view.x} ${view.y} ${view.width} ${view.height}`} aria-hidden="true">
      <path className="pieces" d={pieces} />
      <path className="edges" d={edges} />
    </svg>
  );
});

export function Ground(props: { game: Game; team: Team; ground: Shape; run: Run; fight: Fight | null; clock: Clock }) {
  const { game, team, ground, run, fight, clock } = props;
  const now = useNow(clock);
  const [withWay, setWithWay] = useState(true);
  const [withFoes, setWithFoes] = useState(true);
  /** The foe whose way is shown. */
  const [over, setOver] = useState<Foe | null>(null);

  // The bot of a farm only goes to a small part of the map
  const part = run.is_farm ? run : null;
  const { whole, at } = useMemo(() => {
    const places = part && [...part.looks.at, ...part.foes.filter((it) => !it.aside).flatMap((it) => it.way.map(([, x, y]): Place => [x, y]))];
    const around = (all: number[]) => all.flatMap((it) => [it - BESIDE, it + BESIDE]);
    const xs = places ? around(places.map((it) => it[0])) : ground.pieces.flatMap((it) => [it[1], it[2], it[4], it[5]]);
    const ys = places ? around(places.map((it) => it[1])) : ground.pieces.flatMap((it) => [it[0], it[3]]);
    const most = (all: number[], than: (a: number, b: number) => number) => all.reduce((a, b) => than(a, b));
    const [left, right, low, high] = [most(xs, Math.min), most(xs, Math.max), most(ys, Math.min), most(ys, Math.max)];
    const scale = (WIDTH - 2 * EDGE) / Math.max(1, right - left);
    return {
      whole: { x: 0, y: 0, width: WIDTH, height: Math.round((high - low) * scale + 2 * EDGE) } satisfies View,
      at: ([x, y]: Place): Place => [EDGE + (x - left) * scale, EDGE + (high - y) * scale],
    };
  }, [ground, part]);

  const { view, svg, pixel, zoom, reset, isWhole, moving } = useView(whole);

  const look = Math.min(run.looks.at.length - 1, Math.floor(now / run.looks.every));
  const line = (all: Place[]) => all.map((it) => at(it).map((one) => one.toFixed(1)).join(",")).join(" ");
  // Whoever died in the same fight lies in the same place
  const graves = run.fights.map(({ at, deaths }) => ({ at, deaths: deaths.filter((it) => it.t <= now) })).filter((it) => it.deaths.length > 0);
  const here = run.looks.at[look];
  const isAlive = (died: number | null) => died === null || died > now;
  const wanted = run.foes.filter((it) => !it.aside);
  const alive = wanted.filter((it) => isAlive(it.died)).length;
  const byFoes = run.foes.filter(isKilledByFoes).length;
  const endOfFoe = ({ died, by }: Foe) => {
    if (died === null) return "never killed";
    const killer = by && ("kind" in by ? `the foe ${run.kinds[by.kind]?.name}` : team.members[by.member]?.name);
    return `killed at ${timeOf(died)}${killer ? ` by ${killer}` : ""}`;
  };
  const textOf = ({ member, t, by, skill }: Death) =>
    `${team.members[member]?.name} died at ${timeOf(t)}, killed by ${by ?? "nobody"}${skill === 0 ? "" : ` with ${game.skillName(skill)}`}`;

  return (
    <section className="pane ground" aria-label="Map">
      <div className="head">
        <h2>Map</h2>
        <small>{fight ? `fight ${run.fights.indexOf(fight) + 1} of ${run.fights.length}` : `${alive} of ${wanted.length} foes alive`}</small>
        <label className="check last">
          <input type="checkbox" checked={withWay} onChange={(event) => setWithWay(event.currentTarget.checked)} />
          Way
        </label>
        <label className="check">
          <input type="checkbox" checked={withFoes} onChange={(event) => setWithFoes(event.currentTarget.checked)} />
          Foes
        </label>
        <button type="button" className="ghost" disabled={isWhole} onClick={reset}>
          <Icon of="whole" />
          {part ? "Whole way" : "Whole map"}
        </button>
      </div>
      <div className="map">
        <Land ground={ground} view={view} at={at} />
        <svg
          ref={svg}
          className={isWhole ? "" : "is-near"}
          viewBox={`${view.x} ${view.y} ${view.width} ${view.height}`}
          role="img"
          aria-label={`The way of the party until ${timeOf(now)}. ${alive} foes are alive.`}
          {...moving}
        >
          {withWay && <polyline className="way under" points={line(run.looks.at)} />}
          {withWay && <polyline className="way" points={line(run.looks.at.slice(0, look + 1))} />}
          {over && (
            <polyline
              className="way of-foe"
              points={line([
                ...over.way.filter((it) => it[0] < Math.min(now, over.died ?? now)).map(([, x, y]): Place => [x, y]),
                placeOf(over, now),
              ])}
            />
          )}
          {ground.shrines.map((it, index) => {
            const [x, y] = at(it);
            return (
              <path key={index} className="shrine" d={`M${x} ${y - 7 * pixel} l${6 * pixel} ${12 * pixel} h${-12 * pixel}Z`}>
                <title>Shrine</title>
              </path>
            );
          })}
          {withFoes &&
            run.foes.map((foe, index) => {
              const [x, y] = at(placeOf(foe, now));
              const lives = isAlive(foe.died);
              const kind = !lives ? (isKilledByFoes(foe) ? "foe by-foes" : "foe dead") : foe.aside ? "foe aside" : "foe";
              return (
                <circle
                  key={index}
                  className={kind}
                  cx={x}
                  cy={y}
                  r={(lives ? 4 : 2.8) * pixel}
                  onPointerEnter={() => setOver(foe)}
                  onPointerLeave={() => setOver(null)}
                >
                  <title>
                    {run.kinds[foe.kind]?.name}, {endOfFoe(foe)}
                  </title>
                </circle>
              );
            })}
          {fight && <circle className="here" cx={at(fight.at)[0]} cy={at(fight.at)[1]} r={16 * pixel} />}
          {graves.map(({ at: place, deaths }, index) => {
            const [x, y] = at(place);
            const half = 5 * pixel;
            return (
              <g key={index}>
                <title>{deaths.map(textOf).join("\n")}</title>
                <path className="death" d={`M${x - half} ${y - half}l${2 * half} ${2 * half}m0 ${-2 * half}l${-2 * half} ${2 * half}`} />
                {deaths.length > 1 && (
                  <text className="deaths" x={x + 8 * pixel} y={y + 4 * pixel} fontSize={12 * pixel} strokeWidth={3 * pixel}>
                    {deaths.length}
                  </text>
                )}
              </g>
            );
          })}
          {here && <circle className="party" cx={at(here)[0]} cy={at(here)[1]} r={7 * pixel} />}
        </svg>
        <div className="zoom">
          <button type="button" aria-label="Closer" title="Closer" onClick={() => zoom(0.6)}>
            <Icon of="plus" />
          </button>
          <button type="button" aria-label="Farther" title="Farther" disabled={isWhole} onClick={() => zoom(1 / 0.6)}>
            <Icon of="minus" />
          </button>
        </div>
      </div>
      <ul className="legend">
        <li>
          <i className="party" /> Party
        </li>
        <li>
          <i className="foe" /> Foe
        </li>
        <li>
          <i className="foe dead" /> Killed
        </li>
        {wanted.length < run.foes.length && (
          <li title="The bot leaves them alone.">
            <i className="foe aside" /> Other foe
          </li>
        )}
        {byFoes > 0 && (
          <li
            title={`${count(byFoes, "foe")} ${byFoes === 1 ? "was" : "were"} killed by other foes. Armies at war begin to fight as soon as the party has both on its compass, even where it cannot walk to them.`}
          >
            <i className="foe by-foes" /> {byFoes} killed by other foes
          </li>
        )}
        <li>
          <i className="death" /> Death
        </li>
        <li>
          <i className="shrine" /> Shrine
        </li>
      </ul>
    </section>
  );
}

/** What is seen of the map, which can be moved and looked at from closer. */
function useView(whole: View) {
  const svg = useRef<SVGSVGElement>(null);
  const [view, setView] = useState(whole);
  const [size, setSize] = useState({ width: WIDTH, height: whole.height });
  const held = useRef<{ x: number; y: number; view: View } | null>(null);
  useLayoutEffect(() => setView(whole), [whole]);
  useLayoutEffect(() => {
    const own = svg.current!;
    const watch = new ResizeObserver(() => setSize({ width: own.clientWidth || WIDTH, height: own.clientHeight || whole.height }));
    watch.observe(own);
    return () => watch.disconnect();
  }, []);
  /** So long is a pixel of the page on the map. */
  const pixel = Math.max(view.width / size.width, view.height / size.height);
  const isWhole = view.width >= whole.width;
  const within = (next: View): View =>
    next.width >= whole.width
      ? whole
      : {
          ...next,
          x: Math.min(whole.width - next.width / 2, Math.max(-next.width / 2, next.x)),
          y: Math.min(whole.height - next.height / 2, Math.max(-next.height / 2, next.y)),
        };
  /** Around the middle, or around a point that is given in parts of what is seen. */
  const zoom = (by: number, x = 0.5, y = 0.5) =>
    setView((it) => {
      const width = Math.max(CLOSEST, it.width * by);
      const height = (width * whole.height) / whole.width;
      return within({ x: it.x + (it.width - width) * x, y: it.y + (it.height - height) * y, width, height });
    });
  const turn = useRef<(event: WheelEvent) => void>(() => {});
  turn.current = (event) => {
    event.preventDefault();
    const { left, top, width, height } = svg.current!.getBoundingClientRect();
    // The map is in the middle of its place
    const x = 0.5 + ((event.clientX - left - width / 2) * pixel) / view.width;
    const y = 0.5 + ((event.clientY - top - height / 2) * pixel) / view.height;
    zoom(Math.exp(Math.sign(event.deltaY) * 0.2), x, y);
  };
  useEffect(() => {
    const own = svg.current!;
    const listen = (event: WheelEvent) => turn.current(event);
    // React's own would let the page scroll as well
    own.addEventListener("wheel", listen, { passive: false });
    return () => own.removeEventListener("wheel", listen);
  }, []);
  const moving = {
    onPointerDown: (event: Pointed) => {
      if (isWhole || event.button !== 0) return;
      held.current = { x: event.clientX, y: event.clientY, view };
      svg.current!.setPointerCapture(event.pointerId);
    },
    onPointerMove: (event: Pointed) => {
      const from = held.current;
      if (!from) return;
      setView(within({ ...from.view, x: from.view.x - (event.clientX - from.x) * pixel, y: from.view.y - (event.clientY - from.y) * pixel }));
    },
    onPointerUp: () => void (held.current = null),
    onPointerCancel: () => void (held.current = null),
  };
  return { view, svg, pixel, zoom, isWhole, moving, reset: () => setView(whole) };
}
