// The map of a run: the ground, the way of the party, the foes, and who died where. A slider goes through the time.

import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Game } from "./numbers";
import { clock, count, type Foe, type Ground as Shape, isKilledByFoes, placeOf, type Run } from "./runs";
import type { Team } from "./team";

const WIDTH = 1_000;
const EDGE = 24;
/** How much faster than the game the replay goes. */
const FASTER = 40;

type Place = [x: number, y: number];

export function Ground({ game, team, ground, run }: { game: Game; team: Team; ground: Shape; run: Run }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const end = run.looks.at.length * run.looks.every;
  const [now, setNow] = useState(end);
  const [plays, setPlays] = useState(false);
  /** The foe whose way is shown. */
  const [over, setOver] = useState<Foe | null>(null);

  const { height, at } = useMemo(() => {
    const xs = ground.pieces.flatMap((it) => [it[1], it[2], it[4], it[5]]);
    const ys = ground.pieces.flatMap((it) => [it[0], it[3]]);
    const most = (all: number[], than: (a: number, b: number) => number) => all.reduce((a, b) => than(a, b));
    const [left, right, low, high] = [most(xs, Math.min), most(xs, Math.max), most(ys, Math.min), most(ys, Math.max)];
    const scale = (WIDTH - 2 * EDGE) / Math.max(1, right - left);
    return {
      height: Math.round((high - low) * scale + 2 * EDGE),
      at: ([x, y]: Place): Place => [EDGE + (x - left) * scale, EDGE + (high - y) * scale],
    };
  }, [ground]);

  useEffect(() => {
    const own = canvas.current;
    const paper = own?.getContext("2d");
    if (!own || !paper) return;
    own.width = WIDTH * 2;
    own.height = height * 2;
    paper.scale(2, 2);
    paper.fillStyle = getComputedStyle(own).getPropertyValue("--ground");
    paper.strokeStyle = paper.fillStyle;
    // Without a line around them there are gaps between the pieces
    paper.lineWidth = 0.6;
    for (const [top, topLeft, topRight, bottom, bottomLeft, bottomRight] of ground.pieces) {
      paper.beginPath();
      paper.moveTo(...at([topLeft, top]));
      paper.lineTo(...at([topRight, top]));
      paper.lineTo(...at([bottomRight, bottom]));
      paper.lineTo(...at([bottomLeft, bottom]));
      paper.closePath();
      paper.fill();
      paper.stroke();
    }
  }, [ground, height, at]);

  useEffect(() => {
    if (!plays) return;
    let last = performance.now();
    let frame = requestAnimationFrame(function step(time) {
      const more = (time - last) * FASTER;
      last = time;
      setNow((before) => {
        if (before + more >= end) setPlays(false);
        return Math.min(end, before + more);
      });
      frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [plays, end]);

  const look = Math.min(run.looks.at.length - 1, Math.floor(now / run.looks.every));
  const line = (all: Place[]) => all.map((it) => at(it).map((one) => one.toFixed(1)).join(",")).join(" ");
  const way = line(run.looks.at.slice(0, look + 1));
  const deaths = run.fights.flatMap((fight) => fight.deaths.map((it) => ({ ...it, at: fight.at }))).filter((it) => it.t <= now);
  const here = run.looks.at[look];
  const health = run.looks.health[look] ?? [];
  const isAlive = (died: number | null) => died === null || died > now;
  const alive = run.foes.filter((it) => isAlive(it.died)).length;
  const byFoes = run.foes.filter(isKilledByFoes).length;
  const nameOf = (foe: Foe) => run.kinds[foe.kind]?.name;
  const endOfFoe = ({ died, by }: Foe) => {
    if (died === null) return "never killed";
    const killer = by && ("kind" in by ? `the foe ${run.kinds[by.kind]?.name}` : team.members[by.member]?.name);
    return `killed at ${clock(died)}${killer ? ` by ${killer}` : ""}`;
  };

  return (
    <section class="ground">
      <h3>The way over the map</h3>
      <div class="map" style={{ aspectRatio: `${WIDTH} / ${height}` }}>
        <canvas ref={canvas} aria-hidden="true" />
        <svg
          viewBox={`0 0 ${WIDTH} ${height}`}
          role="img"
          aria-label={`The way of the party until ${clock(now)}. ${alive} foes are alive.`}
        >
          <polyline class="way" points={way} />
          {over && (
            <polyline
              class="way of-foe"
              points={line([...over.way.filter((it) => it[0] < Math.min(now, over.died ?? now)).map(([, x, y]): Place => [x, y]), placeOf(over, now)])}
            />
          )}
          {ground.shrines.map((it, index) => {
            const [x, y] = at(it);
            return (
              <path key={index} class="shrine" d={`M${x} ${y - 8} ${x + 7} ${y + 6} ${x - 7} ${y + 6}Z`}>
                <title>Shrine</title>
              </path>
            );
          })}
          {run.foes.map((foe, index) => {
            const [x, y] = at(placeOf(foe, now));
            const lives = isAlive(foe.died);
            const kind = lives ? "foe" : isKilledByFoes(foe) ? "foe by-foes" : "foe dead";
            return (
              <circle
                key={index}
                class={kind}
                cx={x}
                cy={y}
                r={lives ? 5 : kind === "foe dead" ? 3 : 4}
                onPointerEnter={() => setOver(foe)}
                onPointerLeave={() => setOver(null)}
              >
                <title>
                  {nameOf(foe)}, {endOfFoe(foe)}
                </title>
              </circle>
            );
          })}
          {deaths.map((death, index) => {
            const [x, y] = at(death.at);
            // Several of one fight stand side by side
            const step = 9 * deaths.slice(0, index).filter((it) => it.at === death.at).length;
            return (
              <path key={index} class="death" d={`M${x - 5 + step} ${y - 5}l10 10m0-10l-10 10`}>
                <title>
                  {`${team.members[death.member]?.name} died at ${clock(death.t)}, killed by ${death.by ?? "nobody"}`}
                  {death.skill !== 0 && ` with ${game.skillName(death.skill)}`}
                </title>
              </path>
            );
          })}
          {here && <circle class="party" cx={at(here)[0]} cy={at(here)[1]} r={9} />}
        </svg>
      </div>
      <ul class="legend">
        <li>
          <i class="party" /> The party and its way
        </li>
        <li>
          <i class="foe" /> Foe
        </li>
        <li>
          <i class="foe dead" /> Killed foe
        </li>
        {byFoes > 0 && (
          <li>
            <i class="foe by-foes" /> Killed by other foes
          </li>
        )}
        <li>
          <i class="death" /> Death in the party
        </li>
        <li>
          <i class="shrine" /> Shrine
        </li>
      </ul>
      {byFoes > 0 && (
        <p class="quiet">
          {count(byFoes, "foe")} {byFoes === 1 ? "was" : "were"} killed by other foes. Armies at war begin to fight as soon as the party has both on its
          compass, even where it cannot walk to them.
        </p>
      )}
      <div class="replay">
        <button
          type="button"
          onClick={() => {
            if (now >= end) setNow(0);
            setPlays(!plays);
          }}
        >
          {plays ? "Pause" : "Play"}
        </button>
        <input
          type="range"
          aria-label="Time"
          aria-valuetext={clock(now)}
          min={0}
          max={end}
          step={run.looks.every}
          value={now}
          onInput={(event) => {
            setPlays(false);
            setNow(Number(event.currentTarget.value));
          }}
        />
        <output>{clock(now)}</output>
      </div>
      <ul class="healths">
        {team.members.map((member, index) => {
          const percent = health[index] ?? 0;
          return (
            <li key={index} class={percent <= 0 ? "is-dead" : ""}>
              <span>{member.name}</span>
              <span class="meter">
                <span style={{ width: `${percent}%` }} />
              </span>
              <span class="number">{percent <= 0 ? "dead" : `${Math.round(percent)}%`}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
