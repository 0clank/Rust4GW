// What a new player does next, from the first area to hard mode: /beginner-path

import "../site/look.css";
import "../site/lists.css";
import "../shared/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Game } from "../build-editor/numbers";
import { Bar } from "../site/bar";
import type { Files } from "../site/data";
import { load, loadFacts } from "../site/load";
import { linkTo, setAddress } from "../site/now";
import { useOwned } from "../site/owned";
import { Sign } from "../site/ui";
import { CLASSES, whyOf } from "../site/words";
import { readHave } from "../team-finder/have";
import { nextOf, startOf, stepsIn, stepsOf } from "./path";
import { STAGES, STARTS, type Link, type Start, type Step } from "./steps";
import { TeamOf } from "./team";

export interface Loaded {
  game: Game;
  sources: Files["sources"];
}

const idOf = (step: Step) => `step-${step.slug}`;

export function BeginnerPage() {
  const [done, tick] = useOwned("steps");
  const [start, setStart] = useState<Start>(() => startOf(new URLSearchParams(location.search).get("from"), done));
  const [profession, setProfession] = useState(() => {
    const asked = new URLSearchParams(location.search).get("class");
    return CLASSES.find((it) => it === asked) ?? readHave("").classes[0] ?? CLASSES[0]!;
  });
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    Promise.all([loadFacts(), load("sources")]).then(
      ([facts, sources]) => setLoaded({ game: new Game(facts), sources }),
      (error: unknown) => setFailed(whyOf(error)),
    );
  }, []);
  const begin = (from: Start) => {
    setStart(from);
    setAddress({ from });
  };
  const play = (as: string) => {
    setProfession(as);
    setAddress({ class: as });
  };

  const next = nextOf(start, done);
  const all = stepsOf(start);
  const doneOf = (steps: readonly Step[]) => steps.filter((it) => done.has(it.slug)).length;
  return (
    <>
      <Bar at="beginner-path" />
      <main className="beginner">
        <header>
          <h1>Beginner path</h1>
          <p>What to do next when you are new to Guild Wars, step by step until hard mode. Tick off what you have done.</p>
          <h2>Where does your character begin?</h2>
          <div className="starts" role="group" aria-label="Where your character begins">
            {STARTS.map((it) => (
              <button key={it.key} type="button" aria-pressed={it.key === start} onClick={() => begin(it.key)}>
                <b>{it.name}</b>
                <small>{it.what}</small>
              </button>
            ))}
          </div>
        </header>
        <aside>
          <section className="pane next-step" aria-label="Your next step">
            <div className="head">
              <h2>{next ? "Your next step" : "You have done it all"}</h2>
              <small className="last">{`${doneOf(all)} of ${all.length} done`}</small>
            </div>
            <i className="so-far-bar" style={{ "--part": `${(100 * doneOf(all)) / all.length}%` }} />
            {next ? (
              <>
                <a href={`#${idOf(next)}`}>{next.name}</a>
                <p>{next.what}</p>
                <Links of={next} />
                <button type="button" className="act" onClick={() => tick(next.slug, true)}>
                  Done
                </button>
              </>
            ) : (
              <p>
                The rest is up to you. <a href={linkTo("progress", null)}>My progress</a> has all vanquishes, missions, heroes and elites to tick off.
              </p>
            )}
          </section>
          <Reforged />
        </aside>
        <div className="stages">
          {STAGES.map((stage, at) => {
            const steps = stepsIn(stage, start);
            return (
              <section key={stage.name} className="pane stage" aria-label={stage.names?.[start] ?? stage.name}>
                <div className="head">
                  <i>{at + 1}</i>
                  <h2>{stage.names?.[start] ?? stage.name}</h2>
                  <small className={doneOf(steps) === steps.length ? "last good" : "last"}>{`${doneOf(steps)} of ${steps.length}`}</small>
                </div>
                <p className="about-stage">{stage.what}</p>
                <ol>
                  {steps.map((it) => (
                    <StepLine key={it.slug} step={it} isDone={done.has(it.slug)} isNext={it === next} tick={(is) => tick(it.slug, is)} />
                  ))}
                </ol>
                {stage.extra && <TeamOf key={stage.extra} what={stage.extra} loaded={loaded} failed={failed} profession={profession} play={play} />}
              </section>
            );
          })}
        </div>
      </main>
    </>
  );
}

function StepLine({ step, isDone, isNext, tick }: { step: Step; isDone: boolean; isNext: boolean; tick: (is: boolean) => void }) {
  return (
    <li id={idOf(step)} className={isDone ? "is-done" : isNext ? "is-next" : undefined}>
      <label className="check">
        <input type="checkbox" checked={isDone} onChange={(event) => tick(event.currentTarget.checked)} />
        <b>{step.name}</b>
        {step.needs && <small>Needs {step.needs}</small>}
      </label>
      {!isDone && (
        <>
          <p>{step.what}</p>
          <Links of={step} />
        </>
      )}
    </li>
  );
}

const SIGN = { quests: "quest", campaign: "book", npcs: "user", foes: "skull", "map-viewer": "map", tours: "eye" } as const;
const signOf = ({ to }: Link) => (to in SIGN ? SIGN[to as keyof typeof SIGN] : "right");
const addressOf = ({ to, slug, mode }: Link) => (to === "map-viewer" ? linkTo(to, null, { map: slug, mode: "normal" }) : linkTo(to, slug, { mode }));

const Links = ({ of: { links = [] } }: { of: Step }) =>
  links.length > 0 && (
    <span className="step-links">
      {links.map((it) => (
        <a key={it.name} className="button" href={addressOf(it)}>
          <Sign of={signOf(it)} size={14} />
          {it.name}
        </a>
      ))}
    </span>
  );

/** https://wiki.guildwars.com/wiki/Reforged_Mode */
const Reforged = () => (
  <section className="pane reforged" aria-label="Reforged Mode">
    <div className="head">
      <h2>Reforged Mode</h2>
      <small className="last">Beta since May 2026</small>
    </div>
    <p>New characters begin in it, unless you turn it off while you make one. Keep it on: it makes the beginning easier.</p>
    <ul>
      <li>Skills cost half as much, 500 gold at most.</li>
      <li>Missions and many quests of Prophecies give more experience and gold, and foes there 5% more in normal mode.</li>
      <li>Before the Searing, foes have less health and armor. New quests lead through the area and give you Devona as a hero.</li>
      <li>The henchmen of early Prophecies have higher levels and better skills.</li>
    </ul>
    <p>
      In a big city, a Shrine to Godly Accoutrements turns it on and off. A party only has the changed areas if everybody in it uses the mode.{" "}
      <a href="https://wiki.guildwars.com/wiki/Reforged_Mode" target="_blank" rel="noreferrer">
        Wiki page
      </a>
    </p>
    <p className="quiet">Our simulation does not know this mode. All numbers on this page are without it.</p>
  </section>
);
