// Whether a way works: how many runs survive, what they kill, where one died, and the health over the time.

import { useNow, usePlays, type Clock } from "../build-editor/clock";
import type { Game } from "../build-editor/numbers";
import { clock as timeOf, type Run } from "../build-editor/runs";
import { Icon, Sign } from "../site/ui";
import { amount } from "../site/words";
import { beginsOf, endOf, healthOf, isThrough, killedIn, nameOfWanted, verdictOf, type Ended } from "./result";
import { titleOf, type NameOf } from "./words";
import type { AsBot, Way } from "./way";

/** What was played, and of which way. */
export interface Played {
  way: Way;
  stepOf: AsBot["stepOf"];
  /** In the order of their seeds. */
  runs: Run[];
  first: number;
}

const seconds = ([least, most]: [number, number]) => (least === most ? `${least} s` : `${least} to ${most} s`);

/** What happened at the end of a run that did not come through, in a sentence. */
function wordsOf(game: Game, run: Run, ended: Ended): string {
  const { death, why, left } = ended;
  const name = nameOfWanted(run);
  const rest = left > 0 ? ` ${amount(left)} ${left === 1 && name.endsWith("s") ? name.slice(0, -1) : name} ${left === 1 ? "was" : "were"} still alive.` : "";
  if (death) return `${death.by ?? "Something"} killed you ${death.skill ? `with ${game.skillName(death.skill)}` : "with a plain attack"} after ${timeOf(death.t)}.${rest}`;
  return why.includes("the player died") ? `You died after ${timeOf(ended.time)}.${rest}` : `The way stopped after ${timeOf(ended.time)}: ${why}.`;
}

export function Verdict(props: { game: Game; played: Played; isOld: boolean; watch: (run: Run) => void }) {
  const { game, played, watch } = props;
  const { runs, way, first } = played;
  const verdict = verdictOf(way.steps, runs);
  const [one] = runs;
  if (!verdict || !one) return null;
  const { wanted, through } = verdict;
  const name = nameOfWanted(one);
  const numberOf = (run: Run) => run.seed - first + 1;
  const bad = runs.filter((it) => !isThrough(it));
  const example = bad[0];
  const ended = example && endOf(example, played.stepOf);
  const isSafe = through >= runs.length * 0.9;
  const kills =
    wanted === 0 ? " No foes stand where it pulls or fights." : wanted === null || through === 0 ? "" : verdict.complete === through ? ` All of them kill all ${amount(wanted)} ${name}.` : ` ${verdict.complete} of them kill all ${amount(wanted)} ${name}.`;
  return (
    <div className={props.isOld ? "verdict is-old" : "verdict"}>
      {props.isOld && <p className="fair">You have changed the way since then. Try it again.</p>}
      <p className={`how-many is-${isSafe ? "good" : through >= runs.length / 2 ? "fair" : "bad"}`}>
        {through} of {runs.length}
      </p>
      <p>
        {runs.length === 1 ? "run survives." : "runs survive."}
        {kills}
      </p>
      <ul className="cells" aria-label="Foes killed in each run">
        {runs.map((run) => {
          const killed = killedIn(run);
          const level = !isThrough(run) ? "bad" : wanted !== null && killed < wanted ? "fair" : "good";
          return (
            <li key={run.seed}>
              <button type="button" className={`is-${level}`} title={`Watch run ${numberOf(run)}`} aria-label={`Run ${numberOf(run)}: ${killed} killed. Watch it`} onClick={() => watch(run)}>
                {killed}
              </button>
            </li>
          );
        })}
      </ul>
      <p className="quiet">{name === "foes" ? "Foes" : name.charAt(0).toUpperCase() + name.slice(1)} killed in each run. A click shows the run on the map.</p>
      {example && ended && (
        <section className="ended">
          <h3>
            <Sign of="warning" size={17} />
            Run {numberOf(example)} {ended.death || ended.why.includes("the player died") ? "died" : "stopped"}
            {ended.step === undefined ? "" : ` in step ${ended.step + 1}`}
          </h3>
          <p>{wordsOf(game, example, ended)}</p>
          <button type="button" onClick={() => watch(example)}>
            <Sign of="play" size={13} />
            Watch run {numberOf(example)}
          </button>
        </section>
      )}
      <dl className="facts">
        {verdict.seconds && (
          <div>
            <dt>Time of one run</dt>
            <dd>{seconds(verdict.seconds)}</dd>
          </div>
        )}
        {verdict.inAnHour >= 1 && (
          <div title="Without breaks, loading and the way back">
            <dt>Killed in an hour</dt>
            <dd>up to {amount(Math.round(verdict.inAnHour / 10) * 10)}</dd>
          </div>
        )}
        {verdict.lowest !== null && (
          <div>
            <dt>Lowest health</dt>
            <dd>{verdict.lowest}%</dd>
          </div>
        )}
      </dl>
    </div>
  );
}

const WIDTH = 1_000;
const HEIGHT = 100;

/** The health of the player over the time. While a run is watched, it is that of this run, and a click goes to that moment. */
export function Health({ played, watched, close, nameOf }: { played: Played; watched: { run: Run; clock: Clock } | null; close: () => void; nameOf: NameOf }) {
  const health = watched ? healthOf([watched.run]) : healthOf(played.runs);
  if (!health || health.usual.length < 2) return null;
  const { every, usual, least, most } = health;
  const x = (look: number) => (look * WIDTH) / (usual.length - 1);
  const y = (percent: number) => HEIGHT - percent;
  const line = (all: number[], from = 0) => all.map((it, look) => `${x(look + from).toFixed(1)} ${y(it)}`);
  const end = (usual.length - 1) * every;
  const through = played.runs.filter(isThrough).length;
  const begins = watched ? beginsOf(watched.run, played.stepOf) : null;
  return (
    <section className="pane health" aria-label="Your health on the way">
      <div className="head">
        {watched ? (
          <Player clock={watched.clock} name={`Run ${watched.run.seed - played.first + 1}`} close={close} />
        ) : (
          <>
            <h2>Your health on the way</h2>
            <small>{through > 1 ? `line: usual run, area: best to worst of the ${through} that worked` : ""}</small>
            <small className="last">lowest {Math.min(...least)}%</small>
          </>
        )}
      </div>
      <div className="chart">
        <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" role="img" aria-label={`The health falls to ${Math.min(...usual)}%.`}>
          <path className="grid" d={`M0 ${HEIGHT / 2}H${WIDTH}M0 0H${WIDTH}M0 ${HEIGHT}H${WIDTH}`} />
          {!watched && <path className="area" d={`M${line(most).join("L")}L${line(least).reverse().join("L")}Z`} />}
          <path className="usual" d={`M${line(usual).join("L")}`} />
        </svg>
        {begins && [...begins].map(([step, t]) => <i key={step} style={{ left: `${Math.min(100, (100 * t) / end)}%` }} title={titleOf(played.way.steps[step]!, null, nameOf)}>{step + 1}</i>)}
        {watched && <Scrub clock={watched.clock} end={end} />}
      </div>
      <div className="times">
        {[0, 0.25, 0.5, 0.75, 1].map((it) => (
          <span key={it}>{timeOf(end * it)}</span>
        ))}
      </div>
    </section>
  );
}

function Player({ clock, name, close }: { clock: Clock; name: string; close: () => void }) {
  const plays = usePlays(clock);
  return (
    <>
      <button type="button" onClick={() => clock.toggle()}>
        <Icon of={plays ? "pause" : "play"} />
        {plays ? "Pause" : "Play"}
      </button>
      <h2>{name}</h2>
      <TimeNow clock={clock} />
      <button type="button" className="ghost last" onClick={close}>
        <Icon of="close" />
        Back to all runs
      </button>
    </>
  );
}

const TimeNow = ({ clock }: { clock: Clock }) => <small className="number">{timeOf(useNow(clock))}</small>;

function Scrub({ clock, end }: { clock: Clock; end: number }) {
  const now = useNow(clock);
  return (
    <>
      <b style={{ left: `${Math.min(100, (100 * now) / end)}%` }} />
      <input type="range" aria-label="Time" min={0} max={end} step={100} value={now} onInput={(event) => clock.set(event.currentTarget.valueAsNumber)} />
    </>
  );
}
