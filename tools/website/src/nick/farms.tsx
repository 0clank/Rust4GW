// The farms for what Nicholas wants. One of them is shown with its way, the solo farms first.

import { useEffect, useMemo, useState } from "react";
import type { Game } from "../build-editor/numbers";
import { addressOf, loadPresets, memberFrom, type BuildPreset } from "../build-editor/presets";
import { newTeam, type Member } from "../build-editor/team";
import { Legs } from "../community/legs";
import { timeOf } from "../community/list";
import type { PlaceOf } from "../community/places";
import type { RouteStep } from "../community/routes";
import { linkOf } from "../route-planner/store";
import type { Way } from "../route-planner/way";
import { Members } from "../shared/members";
import { readGame } from "../shared/one";
import type { Crowd } from "../site/board";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { capital, whyOf } from "../site/words";
import { isSolo, keyOfPlace, type FarmOfNick, type KnownFarm, type NickWeek, type OurFarm, type SimulatedFarm } from "./nick";
import type { Solo } from "./solo";
import { beginOf, WayOn } from "./there";

/** Nothing for a solo farm, which has its sign. */
function partyOf({ party }: FarmOfNick): string {
  if (party === null || party === 1) return "";
  return party <= 3 ? `you and ${party === 2 ? "a hero" : `${party - 1} heroes`}` : `party of ${party}`;
}

const withA = (word: string) => `${/^[aeiou]/.test(word) ? "an" : "a"} ${word}`;

const titleOf = (farm: FarmOfNick): string => {
  if (farm.kind === "ours") return farm.name;
  if (farm.kind === "simulated") return `${farm.where} as ${withA(farm.solo.profession)}`;
  return farm.where;
};

/** Who says that it works. */
const FROM: Record<FarmOfNick["kind"], string> = {
  ours: "One of our bots plays it",
  simulated: "Worked in our simulation",
  known: "From players, in the wiki",
  area: "Where they live",
};

export function FarmsOf({ week: { farms, item, farmed } }: { week: NickWeek }) {
  const [at, setAt] = useState(0);
  const farm = farms[at];
  const hasSolo = farms.some(isSolo);
  return (
    <section className="pane farms-of-nick" aria-label="Where to farm it">
      <div className="head">
        <Sign of="coins" size={15} />
        <h2>{`Where to farm ${farmed?.item ?? item}`}</h2>
        {farms.length > 0 && <small className="last">{hasSolo ? "Solo farms first" : "No solo farm known"}</small>}
      </div>
      {farms.length > 1 && (
        <div className="choices" role="group" aria-label="Farms">
          {farms.map((it, index) => (
            <button key={index} type="button" aria-pressed={index === at} onClick={() => setAt(index)}>
              <b>{titleOf(it)}</b>
              <small>{[FROM[it.kind], partyOf(it)].filter(Boolean).join(", ")}</small>
              {isSolo(it) && <i className="is-solo">Solo</i>}
            </button>
          ))}
        </div>
      )}
      {farm ? <Farm key={at} of={farm} /> : <p>You do not have to farm it: somebody makes or sells it. Under "What he wants" it says who.</p>}
    </section>
  );
}

function Farm({ of }: { of: FarmOfNick }) {
  if (of.kind === "ours") return <Ours of={of} />;
  if (of.kind === "simulated") return <Simulated of={of} />;
  return <Known of={of} />;
}

const Facts = ({ of, all }: { of: FarmOfNick; all: readonly string[] }) => (
  <p className="about-farm">
    {isSolo(of) && <i className="is-solo">Solo</i>}
    {all.filter(Boolean).join(", ")}
  </p>
);

function Ours({ of }: { of: OurFarm }) {
  const { id, name, about, seconds, mode, legs, first, again, places, where } = of;
  const placeOf: PlaceOf = (map, isTown) => places[keyOfPlace(map, isTown)]!;
  return (
    <>
      <div className="farm-words">
        <h3>{`${name}, in ${where}`}</h3>
        <Facts of={of} all={[FROM.ours, partyOf(of), mode ? `${mode} mode` : "", seconds ? `about ${timeOf(seconds)} for a run` : ""]} />
        <p>{about.split("\n")[0]}</p>
        <div className="buttons-of-nick">
          <a className="button is-main" href={linkTo("routes", id)}>
            Build and team
          </a>
        </div>
      </div>
      <Legs legs={legs} first={first} again={again} placeOf={placeOf} />
    </>
  );
}

const GOLD = "gold";

function Known({ of }: { of: KnownFarm }) {
  const { what, where, source, way, spots, isAboutRight, kind } = of;
  const crowds = useMemo((): Crowd[] => [{ at: spots, kind: GOLD }], []);
  const isPvx = !source.includes("guildwars.com");
  const isRound = !isAboutRight && way.legs.at(-1)!.line.length > 1;
  return (
    <>
      <div className="farm-words">
        <h3>{where}</h3>
        <Facts of={of} all={[beginOf(way)]} />
        <p>{what}</p>
        {spots.length > 0 && <p className="quiet">{`Golden: ${isAboutRight ? "bosses who drop it, about there" : "who drops it, where we have recorded them"}.${isRound ? " The line is our idea of a way around." : ""}`}</p>}
        <p className="quiet">
          <a href={source} target="_blank" rel="noreferrer">
            {kind === "area" ? "Its page in the wiki" : isPvx ? "From the PvX wiki" : "From the Guild Wars Wiki"}
          </a>
        </p>
      </div>
      <WayOn way={way} crowds={crowds} />
    </>
  );
}

interface Built {
  game: Game;
  preset: BuildPreset;
  member: Member;
}

async function builtFor({ name, page, profession }: Solo): Promise<Built | null> {
  const [game, { builds }] = await Promise.all([readGame(), loadPresets()]);
  const preset = builds.find((it) => it.name === name && it.page === page && it.build.profession === profession);
  return preset ? { game, preset, member: memberFrom(game, preset.build) } : null;
}

/** The same steps as in the simulation, for the route planner. */
function wayOf({ game, member }: Built, { map, outpost, steps }: Solo, name: string): Way {
  const team = { ...newTeam(game.basics), name, members: [member], map, mode: "normal" as const };
  return { name, map, mode: "normal", from: outpost, steps: steps.map((way) => ({ name: "", parts: way.map((at) => ({ do: "fight", at })) })), isStill: false, team };
}

function Simulated({ of }: { of: SimulatedFarm }) {
  const { solo, slug, where, way, spots } = of;
  const [built, setBuilt] = useState<Built | null>(null);
  const [said, setSaid] = useState("");
  useEffect(() => {
    builtFor(solo).then(setBuilt, (error: unknown) => setSaid(whyOf(error)));
  }, []);
  const crowds = useMemo((): Crowd[] => [{ at: spots, kind: GOLD }], []);
  const steps = useMemo((): RouteStep[] => [{ name: "", parts: [{ do: "fight", points: solo.steps.map((it) => it.at(-1)!) }] }], []);
  const open = async () => {
    try {
      if (built) location.assign(await linkOf(built.game, wayOf(built, solo, `${where}, solo`), slug));
    } catch (error) {
      setSaid(whyOf(error));
    }
  };
  return (
    <>
      <div className="farm-words">
        <h3>{titleOf(of)}</h3>
        <Facts of={of} all={[`Lived through ${solo.lived} of ${solo.runs} simulated runs in normal mode`, `about ${solo.foes === 1 ? "1 foe who drops it" : `${solo.foes} foes who drop it`} in ${timeOf(solo.seconds)}`]} />
        <p>{`${beginOf(way)} Fight your way along the line. The run ends at the last golden ring, and then you begin again.`}</p>
        <p className="quiet">Nobody has tried this one in the game yet. The simulation does not say how many of them really drop it.</p>
      </div>
      {built && (
        <div className="build-of-nick">
          <Members game={built.game} members={[{ ...built.member, name: solo.name }]} />
          <div className="buttons-of-nick">
            <button type="button" className="button is-main" onClick={() => void open()}>
              Open in the route planner
            </button>
            <a className="button" href={addressOf(solo.page)} target="_blank" rel="noreferrer">
              {`${capital(solo.profession)} build in the PvX wiki`}
            </a>
          </div>
        </div>
      )}
      {said && <p className="wrong">{said}</p>}
      <WayOn way={way} crowds={crowds} steps={steps} />
    </>
  );
}
