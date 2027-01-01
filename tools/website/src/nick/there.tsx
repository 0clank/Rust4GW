// The way from an outpost to a map, and to Nicholas.

import { useMemo, useState } from "react";
import { Picture, type Goal } from "../community/legs";
import type { RouteStep } from "../community/routes";
import type { Crowd } from "../site/board";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { fileAddress } from "../site/wiki";
import type { LegThere, NickWeek, WayThere } from "./nick";

/** Where one begins, in words. */
export function beginOf({ from, isMission, legs }: WayThere): string {
  if (from === null) return "No exit leads there. The wiki says how to get in.";
  if (isMission) return `Begin the mission ${from}.`;
  const [first] = legs;
  return legs.length === 1 ? `Leave ${from} into ${first!.name}.` : `Leave ${from} and go through ${legs.slice(0, -1).map((it) => it.name).join(" and ")} to ${legs.at(-1)!.name}.`;
}

interface Props {
  way: WayThere;
  /** Who is there on the last map. */
  crowds?: readonly Crowd[];
  /** What is done on the last map. */
  steps?: readonly RouteStep[];
  /** Whom one goes to there. */
  goal?: Goal | undefined;
}

/** Each map on the way with its way on the ground. Of the last one the whole map. */
export const WayOn = ({ way, crowds, steps, goal }: Props) => (
  <ol className="legs">
    {way.legs.map((leg, at) => (
      <Leg key={at} leg={leg} number={at + 1} from={at === 0 ? way.from : way.legs[at - 1]!.name} to={way.legs[at + 1]?.name} {...(at === way.legs.length - 1 ? { crowds, steps, goal } : {})} />
    ))}
  </ol>
);

const NOTHING: readonly RouteStep[] = [];

function Leg({ leg, number, from, to, crowds, steps, goal }: { leg: LegThere; number: number; from: string | null; to: string | undefined; crowds?: readonly Crowd[] | undefined; steps?: readonly RouteStep[] | undefined; goal?: Goal | undefined }) {
  const { map, slug, name, hasGround, line } = leg;
  const own = useMemo((): RouteStep[] => {
    if (steps) return [...steps];
    return to !== undefined && line.length > 0 ? [{ name: "", parts: [{ do: "exit", points: [line.at(-1)!] }] }] : [...NOTHING];
  }, []);
  const walk = useMemo(() => ({ in: true, lines: [line] }), []);
  return (
    <li>
      <h2>
        <i>{number}</i>
        {slug ? <a href={linkTo("map-viewer", null, { map: slug })}>{name}</a> : name}
      </h2>
      {hasGround ? (
        <Picture map={map} hasGround steps={own} walk={walk} from={from ?? undefined} to={to} label={`The way on ${name}`} isWhole={to === undefined} goal={goal} {...(crowds ? { crowds } : {})} />
      ) : (
        <p className="quiet leg-bare">Nobody has recorded the ground of this map yet.</p>
      )}
    </li>
  );
}

const NAME = "Nicholas the Traveler";

/** With a star where he stands. Where we do not know that yet, it is the picture of the wiki. */
export function PlaceOfNick({ week: { way, map, place, pictures } }: { week: NickWeek }) {
  const goal = place ? { name: NAME, at: place } : undefined;
  const steps = place ? [{ name: NAME, parts: [{ do: "talk" as const, points: [place] }] }] : undefined;
  return (
    <section className="pane to-nick" aria-label="The way to Nicholas">
      <div className="head">
        <Sign of="route" size={15} />
        <h2>The way to Nicholas</h2>
        <a className="last" href="https://wiki.guildwars.com/wiki/Nicholas_the_Traveler" target="_blank" rel="noreferrer">
          Wiki page
        </a>
      </div>
      <p>{beginOf(way)}</p>
      {!place && <WikiMap key={map} names={pictures} map={map} />}
      <WayOn way={way} {...(steps ? { steps } : {})} goal={goal} />
    </section>
  );
}

/** Of several names only one is that of a file, so the next one is tried until one is there. */
function WikiMap({ names, map }: { names: readonly string[]; map: string }) {
  const [at, setAt] = useState(0);
  const name = names[at];
  if (name === undefined) return <p>{`The picture of his place in ${map} could not be loaded. It is on his page in the wiki.`}</p>;
  const address = fileAddress(name);
  return (
    <figure className="place-of-nick">
      <a href={address} target="_blank" rel="noreferrer">
        <img src={address} alt={`The map of ${map} with the place of Nicholas`} onError={() => setAt(at + 1)} />
      </a>
      <figcaption>{`His place in ${map}, from the Guild Wars Wiki`}</figcaption>
    </figure>
  );
}
