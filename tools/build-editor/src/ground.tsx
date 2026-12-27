// The map of a run: the ground, the way of the party, the foes, and who died where, at the time of the replay.

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { useNow, type Clock } from "./clock";
import { sceneryOf, type Scenery } from "./land";
import type { Game } from "./numbers";
import { clock as timeOf, count, type Death, type Fight, type Foe, type Ground as Shape, isKilledByFoes, placeOf, type Run } from "./runs";
import type { Team } from "./team";
import { Icon } from "./ui";

const WIDTH = 1_000;
const EDGE = 24;
/** The picture of the ground is so much finer than the lines on it. */
const FINER = 2;
const CLOSEST = 60;

type Place = [x: number, y: number];
/** What is seen of the map. */
interface View {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The ground that one can walk on, as a picture. */
function usePicture(ground: Shape, height: number, at: (place: Place) => Place): string | null {
  const [address, setAddress] = useState<string | null>(null);
  useEffect(() => {
    const canvas = document.createElement("canvas");
    canvas.width = WIDTH * FINER;
    canvas.height = height * FINER;
    const pen = canvas.getContext("2d");
    if (!pen) return;
    pen.scale(FINER, FINER);
    pen.fillStyle = pen.strokeStyle = "#ece2cc";
    // Without a line around them there are gaps between the pieces
    pen.lineWidth = 0.6;
    for (const [top, topLeft, topRight, bottom, bottomLeft, bottomRight] of ground.pieces) {
      pen.beginPath();
      pen.moveTo(...at([topLeft, top]));
      pen.lineTo(...at([topRight, top]));
      pen.lineTo(...at([bottomRight, bottom]));
      pen.lineTo(...at([bottomLeft, bottom]));
      pen.closePath();
      pen.fill();
      pen.stroke();
    }
    let made: string | null = null;
    let isGone = false;
    canvas.toBlob((picture) => {
      if (!picture || isGone) return;
      made = URL.createObjectURL(picture);
      setAddress(made);
    });
    return () => {
      isGone = true;
      if (made) URL.revokeObjectURL(made);
    };
  }, [ground, height, at]);
  return address;
}

export function Ground(props: { game: Game; team: Team; ground: Shape; run: Run; fight: Fight | null; clock: Clock }) {
  const { game, team, ground, run, fight, clock } = props;
  const now = useNow(clock);
  const [withWay, setWithWay] = useState(true);
  const [withFoes, setWithFoes] = useState(true);
  /** The foe whose way is shown. */
  const [over, setOver] = useState<Foe | null>(null);

  const { whole, at, scale } = useMemo(() => {
    const xs = ground.pieces.flatMap((it) => [it[1], it[2], it[4], it[5]]);
    const ys = ground.pieces.flatMap((it) => [it[0], it[3]]);
    const most = (all: number[], than: (a: number, b: number) => number) => all.reduce((a, b) => than(a, b));
    const [left, right, low, high] = [most(xs, Math.min), most(xs, Math.max), most(ys, Math.min), most(ys, Math.max)];
    const scale = (WIDTH - 2 * EDGE) / Math.max(1, right - left);
    return {
      whole: { x: 0, y: 0, width: WIDTH, height: Math.round((high - low) * scale + 2 * EDGE) } satisfies View,
      at: ([x, y]: Place): Place => [EDGE + (x - left) * scale, EDGE + (high - y) * scale],
      scale,
    };
  }, [ground]);
  const picture = usePicture(ground, whole.height, at);
  const [scenery, setScenery] = useState<Scenery | null>(null);
  useEffect(() => {
    let isGone = false;
    void sceneryOf(ground.id).then((it) => isGone || setScenery(it));
    return () => void (isGone = true);
  }, [ground.id]);

  const { view, svg, pixel, zoom, reset, isWhole, moving } = useView(whole);

  const look = Math.min(run.looks.at.length - 1, Math.floor(now / run.looks.every));
  const line = (all: Place[]) => all.map((it) => at(it).map((one) => one.toFixed(1)).join(",")).join(" ");
  // Whoever died in the same fight lies in the same place
  const graves = run.fights.map(({ at, deaths }) => ({ at, deaths: deaths.filter((it) => it.t <= now) })).filter((it) => it.deaths.length > 0);
  const here = run.looks.at[look];
  const isAlive = (died: number | null) => died === null || died > now;
  const alive = run.foes.filter((it) => isAlive(it.died)).length;
  const byFoes = run.foes.filter(isKilledByFoes).length;
  const endOfFoe = ({ died, by }: Foe) => {
    if (died === null) return "never killed";
    const killer = by && ("kind" in by ? `the foe ${run.kinds[by.kind]?.name}` : team.members[by.member]?.name);
    return `killed at ${timeOf(died)}${killer ? ` by ${killer}` : ""}`;
  };
  const textOf = ({ member, t, by, skill }: Death) =>
    `${team.members[member]?.name} died at ${timeOf(t)}, killed by ${by ?? "nobody"}${skill === 0 ? "" : ` with ${game.skillName(skill)}`}`;
  const corner = scenery && at([scenery.west, scenery.north]);

  return (
    <section class="pane ground" aria-label="Map">
      <div class="head">
        <h2>Map</h2>
        <small>{fight ? `fight ${run.fights.indexOf(fight) + 1} of ${run.fights.length}` : `${alive} of ${run.foes.length} foes alive`}</small>
        <label class="check last">
          <input type="checkbox" checked={withWay} onChange={(event) => setWithWay(event.currentTarget.checked)} />
          Way
        </label>
        <label class="check">
          <input type="checkbox" checked={withFoes} onChange={(event) => setWithFoes(event.currentTarget.checked)} />
          Foes
        </label>
        <button type="button" class="ghost" disabled={isWhole} onClick={reset}>
          <Icon of="whole" />
          Whole map
        </button>
      </div>
      <div class="map">
        <svg
          ref={svg}
          class={isWhole ? "" : "is-near"}
          viewBox={`${view.x} ${view.y} ${view.width} ${view.height}`}
          role="img"
          aria-label={`The way of the party until ${timeOf(now)}. ${alive} foes are alive.`}
          {...moving}
        >
          {scenery && corner && (
            <image
              href={scenery.address}
              x={corner[0]}
              y={corner[1]}
              width={scenery.width * scale}
              height={scenery.height * scale}
              preserveAspectRatio="none"
            />
          )}
          {picture && <image class={scenery ? "walkable" : "walkable alone"} href={picture} width={whole.width} height={whole.height} />}
          {withWay && <polyline class="way under" points={line(run.looks.at)} />}
          {withWay && <polyline class="way" points={line(run.looks.at.slice(0, look + 1))} />}
          {over && (
            <polyline
              class="way of-foe"
              points={line([
                ...over.way.filter((it) => it[0] < Math.min(now, over.died ?? now)).map(([, x, y]): Place => [x, y]),
                placeOf(over, now),
              ])}
            />
          )}
          {ground.shrines.map((it, index) => {
            const [x, y] = at(it);
            return (
              <path key={index} class="shrine" d={`M${x} ${y - 7 * pixel} l${6 * pixel} ${12 * pixel} h${-12 * pixel}Z`}>
                <title>Shrine</title>
              </path>
            );
          })}
          {withFoes &&
            run.foes.map((foe, index) => {
              const [x, y] = at(placeOf(foe, now));
              const lives = isAlive(foe.died);
              const kind = lives ? "foe" : isKilledByFoes(foe) ? "foe by-foes" : "foe dead";
              return (
                <circle
                  key={index}
                  class={kind}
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
          {fight && <circle class="here" cx={at(fight.at)[0]} cy={at(fight.at)[1]} r={16 * pixel} />}
          {graves.map(({ at: place, deaths }, index) => {
            const [x, y] = at(place);
            const half = 5 * pixel;
            return (
              <g key={index}>
                <title>{deaths.map(textOf).join("\n")}</title>
                <path class="death" d={`M${x - half} ${y - half}l${2 * half} ${2 * half}m0 ${-2 * half}l${-2 * half} ${2 * half}`} />
                {deaths.length > 1 && (
                  <text class="deaths" x={x + 8 * pixel} y={y + 4 * pixel} font-size={12 * pixel} stroke-width={3 * pixel}>
                    {deaths.length}
                  </text>
                )}
              </g>
            );
          })}
          {here && <circle class="party" cx={at(here)[0]} cy={at(here)[1]} r={7 * pixel} />}
        </svg>
        <div class="zoom">
          <button type="button" aria-label="Closer" title="Closer" onClick={() => zoom(0.6)}>
            <Icon of="plus" />
          </button>
          <button type="button" aria-label="Farther" title="Farther" disabled={isWhole} onClick={() => zoom(1 / 0.6)}>
            <Icon of="minus" />
          </button>
        </div>
      </div>
      <ul class="legend">
        <li>
          <i class="party" /> Party
        </li>
        <li>
          <i class="foe" /> Foe
        </li>
        <li>
          <i class="foe dead" /> Killed
        </li>
        {byFoes > 0 && (
          <li
            title={`${count(byFoes, "foe")} ${byFoes === 1 ? "was" : "were"} killed by other foes. Armies at war begin to fight as soon as the party has both on its compass, even where it cannot walk to them.`}
          >
            <i class="foe by-foes" /> {byFoes} killed by other foes
          </li>
        )}
        <li>
          <i class="death" /> Death
        </li>
        <li>
          <i class="shrine" /> Shrine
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
  const moving = {
    onWheel: (event: WheelEvent) => {
      event.preventDefault();
      const { left, top, width, height } = svg.current!.getBoundingClientRect();
      // The map is in the middle of its place
      const x = 0.5 + ((event.clientX - left - width / 2) * pixel) / view.width;
      const y = 0.5 + ((event.clientY - top - height / 2) * pixel) / view.height;
      zoom(Math.exp(Math.sign(event.deltaY) * 0.2), x, y);
    },
    onPointerDown: (event: PointerEvent) => {
      if (isWhole || event.button !== 0) return;
      held.current = { x: event.clientX, y: event.clientY, view };
      svg.current!.setPointerCapture(event.pointerId);
    },
    onPointerMove: (event: PointerEvent) => {
      const from = held.current;
      if (!from) return;
      setView(within({ ...from.view, x: from.view.x - (event.clientX - from.x) * pixel, y: from.view.y - (event.clientY - from.y) * pixel }));
    },
    onPointerUp: () => void (held.current = null),
    onPointerCancel: () => void (held.current = null),
  };
  return { view, svg, pixel, zoom, isWhole, moving, reset: () => setView(whole) };
}
