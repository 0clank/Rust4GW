// What somebody has done and has in the game, and where their team goes next: /progress

import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useMemo, useState } from "react";
import { me } from "../account/me";
import { useFiles } from "../database/frame";
import { useArrived } from "../site/arrived";
import { Bar } from "../site/bar";
import type { Files } from "../site/data";
import type { Glyph } from "../site/glyphs";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { setAddress } from "../site/now";
import { useOwned } from "../site/owned";
import { Sign, Tabs, useNarrow } from "../site/ui";
import { HAVE, isOwned, keepHave, readHave, type Have } from "../team-finder/have";
import { useKnown, type Known } from "../team-finder/known";
import { elites, goalsIn, missions, vanquishes } from "./goals";
import { Elites, Heroes, Missions, Vanquishes } from "./lists";
import { WhereNext, type What } from "./where";

export function ProgressPage() {
  const { files, failed } = useFiles("maps", "story", "start");
  const { known, wrong } = useKnown();
  return (
    <>
      <Bar at="progress" />
      {files && known ? <Progress files={files} known={known} /> : <LoadingScreen of={openedTool("progress")} failed={failed || wrong} />}
    </>
  );
}

const SHOWN = ["vanquishes", "missions", "heroes", "elites"] as const;
type Shown = (typeof SHOWN)[number];

interface Figure {
  name: string;
  sign: Glyph;
  shows: Shown;
  /** What the other side of the page looks for from then on. */
  what?: What;
  done: number;
  of: number;
}

const countOf = (all: readonly { slug: string }[], owned: ReadonlySet<string>) => all.filter((it) => owned.has(it.slug)).length;

function Progress({ files, known }: { files: Pick<Files, "maps" | "story" | "start">; known: Known }) {
  const isNarrow = useNarrow();
  const all = useMemo(() => {
    const [toVanquish, toPlay] = [vanquishes(files.maps.maps), missions(files.maps.maps, files.story)];
    return { vanquishes: toVanquish, missions: toPlay, vanquish: goalsIn(toVanquish), mission: goalsIn(toPlay), elites: elites(files.start.skills) };
  }, []);
  const heroes = known.game.facts.heroes.filter((it) => it.profession !== null);

  const vanquished = useOwned("vanquished");
  const normal = useOwned("missions");
  const hard = useOwned("hardMissions");
  const captured = useOwned("elites");
  const [have, setHave] = useState<Have>(() => readHave(""));
  useArrived(HAVE, () => setHave(readHave("")));
  const setWithout = (without: string[]) => {
    const next = { ...have, without };
    keepHave(next);
    setHave(next);
  };

  const [shown, setShown] = useState<Shown>(() => SHOWN.find((it) => it === new URLSearchParams(location.search).get("show")) ?? "vanquishes");
  const [what, setWhat] = useState<What>(shown === "missions" ? "mission" : "vanquish");
  const [tab, setTab] = useState<"done" | "next">("done");
  useEffect(() => setAddress({ show: shown === "vanquishes" ? null : shown }), [shown]);

  const allElites = [...all.elites.values()].flat();
  const figures: Figure[] = [
    { name: "Vanquishes", sign: "swords", shows: "vanquishes", what: "vanquish", done: countOf(all.vanquish, vanquished[0]), of: all.vanquish.length },
    { name: "Missions", sign: "flag", shows: "missions", what: "mission", done: countOf(all.mission, normal[0]), of: all.mission.length },
    { name: "Missions in hard mode", sign: "skull", shows: "missions", what: "hard mission", done: countOf(all.mission, hard[0]), of: all.mission.length },
    { name: "Heroes", sign: "team", shows: "heroes", done: heroes.filter((it) => isOwned(have, it.name)).length, of: heroes.length },
    { name: "Elite skills", sign: "star", shows: "elites", done: countOf(allElites, captured[0]), of: allElites.length },
  ];
  const show = (it: Figure) => {
    setShown(it.shows);
    if (it.what) setWhat(it.what);
    setTab("done");
  };
  const { user, ways } = me();

  const list =
    shown === "vanquishes" ? (
      <Vanquishes campaigns={all.vanquishes} owned={vanquished} />
    ) : shown === "missions" ? (
      <Missions campaigns={all.missions} normal={normal} hard={hard} />
    ) : shown === "heroes" ? (
      <Heroes heroes={heroes} have={have} setWithout={setWithout} />
    ) : (
      <Elites elites={all.elites} owned={captured} />
    );
  const goals = what === "vanquish" ? all.vanquish : all.mission;
  const [done, tick] = what === "vanquish" ? vanquished : what === "mission" ? normal : hard;
  const next = <WhereNext known={known} what={what} choose={setWhat} goals={goals} done={done} tick={tick} have={have} mine={captured[0]} />;
  return (
    <>
      <main className={isNarrow ? "my-progress is-narrow" : "my-progress"}>
        <header>
          <h1>My progress</h1>
          <p>
            {user ? (
              "What you tick here is in your account, and counts on all other pages too."
            ) : (
              <>
                What you tick here stays in this browser, and counts on all other pages too.
                {ways.email && (
                  <>
                    {" "}
                    <a href="/account">Sign in</a> to have it on all your devices.
                  </>
                )}
              </>
            )}
          </p>
        </header>
        {(!isNarrow || tab === "done") && (
          <ul className="done-of" aria-label="How far you are">
            {figures.map((it) => (
              <li key={it.name}>
                <button type="button" aria-pressed={it.shows === shown} onClick={() => show(it)}>
                  <span>
                    <Sign of={it.sign} size={15} />
                    {it.name}
                  </span>
                  <b>
                    {it.done} <small>of {it.of}</small>
                  </b>
                  <i className="bar" style={{ "--part": `${(100 * it.done) / Math.max(1, it.of)}%` }} />
                </button>
              </li>
            ))}
          </ul>
        )}
        {(!isNarrow || tab === "done") && <div className="lists">{list}</div>}
        {/* It goes on playing while the other part is shown */}
        <aside hidden={isNarrow && tab !== "next"}>{next}</aside>
      </main>
      {isNarrow && <Tabs tabs={[["done", "What you have done"], ["next", "Where next?"]]} at={tab} show={setTab} />}
    </>
  );
}
