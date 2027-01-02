// The map of a run: the ground, the way of the party, the foes, and who died where, at the time of the replay.

import { useMemo, useState } from "react";
import { around, Board, type Area, type Crowd, type Place, type Point } from "../site/board";
import { useNow, type Clock } from "./clock";
import type { Game } from "./numbers";
import { outlineOf } from "./outline";
import { clock as timeOf, count, type Death, type Fight, type Foe, type Ground as Shape, isKilledByFoes, placeOf, type Run } from "./runs";
import type { Team } from "./team";

/** So much of the ground is seen beside the way of a farm. */
const BESIDE = 600;

/** The ground that one can walk on, and where it ends. */
function pathsOf({ pieces }: Shape) {
  return {
    ground: pieces.map(([top, topLeft, topRight, bottom, bottomLeft, bottomRight]) => `M${topLeft} ${top}L${topRight} ${top} ${bottomRight} ${bottom} ${bottomLeft} ${bottom}Z`).join(""),
    edges: outlineOf(pieces).map(({ x1, y1, x2, y2 }) => `M${x1} ${y1}L${x2} ${y2}`).join(""),
  };
}

const boundsOf = (points: Iterable<Point>, beside: number): Area =>
  around(Array.from(points, ([x, y]) => ({ west: x - beside, east: x + beside, south: y - beside, north: y + beside }))) ?? { west: -1_000, south: -1_000, east: 1_000, north: 1_000 };

export function Ground(props: { game: Game; team: Team; ground: Shape; run: Run; fight: Fight | null; clock: Clock }) {
  const { game, team, ground, run, fight, clock } = props;
  const now = useNow(clock);
  const [withWay, setWithWay] = useState(true);
  const [withFoes, setWithFoes] = useState(true);
  /** The foe whose way is shown. */
  const [over, setOver] = useState<Foe | null>(null);

  const paths = useMemo(() => pathsOf(ground), [ground]);
  const all = useMemo(() => boundsOf(ground.pieces.flatMap(([top, a, b, bottom, c, d]): Point[] => [[a, top], [b, top], [c, bottom], [d, bottom]]), 0), [ground]);
  // The bot of a farm only goes to a small part of the map
  const area = useMemo(
    () => (run.is_farm ? boundsOf([...run.looks.at, ...run.foes.filter((it) => !it.aside).flatMap((it) => it.way.map(([, x, y]): Point => [x, y]))], BESIDE) : all),
    [run, all],
  );
  const under = useMemo(
    () => (
      <>
        <path className="pieces" d={paths.ground} />
        <path className="edges" d={paths.edges} />
      </>
    ),
    [paths],
  );
  const land = useMemo(() => ({ map: ground.id, within: [paths.ground] }), [ground, paths]);

  const look = Math.min(run.looks.at.length - 1, Math.floor(now / run.looks.every));
  const gone = useMemo(() => run.looks.at.slice(0, look + 1), [run, look]);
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

  const crowds = useMemo<Crowd[]>(() => {
    const at = (of: (foe: Foe) => boolean) => (withFoes ? run.foes.filter(of).map((it) => placeOf(it, now)) : []);
    return [
      { at: at((it) => !isAlive(it.died)), color: "#6d6680", isOnlyDeep: true },
      { at: at((it) => isAlive(it.died) && it.aside === true), kind: "other", isOnlyDeep: true },
      { at: at((it) => isAlive(it.died) && !it.aside), isOnlyDeep: true },
      { at: here ? [here] : [], kind: "accent", profession: team.members[0]?.profession, boss: true, isOnlyDeep: true },
    ];
  }, [run, now, withFoes]);
  const marks = (place: Place) => {
    const at = (point: Point) => `translate(${place.at(...point).map((it) => it.toFixed(1)).join(" ")})`;
    return (
      <>
        {withWay && <path className="way under" d={place.line(run.looks.at)} />}
        {withWay && <path className="way" d={place.line(gone)} />}
        {over && <path className="way of-foe" d={place.line([...over.way.filter((it) => it[0] < Math.min(now, over.died ?? now)).map(([, x, y]): Point => [x, y]), placeOf(over, now)])} />}
        {ground.shrines.map((it, index) => (
          <path key={index} className="shrine" transform={at(it)} d="M0-7l6 12h-12Z">
            <title>Shrine</title>
          </path>
        ))}
        {withFoes &&
          run.foes.map((foe, index) => {
            const lives = isAlive(foe.died);
            const kind = !lives ? (isKilledByFoes(foe) ? "foe by-foes" : "foe dead") : foe.aside ? "foe aside" : "foe";
            return (
              <circle key={index} className={place.isDeep ? "foe is-deep" : kind} transform={at(placeOf(foe, now))} r={place.isDeep ? 9 : lives ? 4 : 2.8} onPointerEnter={() => setOver(foe)} onPointerLeave={() => setOver(null)}>
                <title>
                  {run.kinds[foe.kind]?.name}, {endOfFoe(foe)}
                </title>
              </circle>
            );
          })}
        {fight && <circle className="here" transform={at(fight.at)} r={16} />}
        {graves.map(({ at: point, deaths }, index) => (
          <g key={index} transform={at(point)}>
            <title>{deaths.map(textOf).join("\n")}</title>
            <path className="death" d="M-5-5l10 10m0-10l-10 10" />
            {deaths.length > 1 && (
              <text className="deaths" x={8} y={4}>
                {deaths.length}
              </text>
            )}
          </g>
        ))}
        {here && !place.isDeep && <circle className="party" transform={at(here)} r={7} />}
      </>
    );
  };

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
      </div>
      <div className="map">
        <Board label={`The way of the party until ${timeOf(now)}. ${alive} foes are alive.`} area={area} all={all} ground={under} land={land} crowds={crowds} marks={marks} />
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
          <li title="This farm leaves them alone.">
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
