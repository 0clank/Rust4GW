// On the page of a foe: how many of the party it killed in the simulation.

import { useEffect, useState } from "react";
import { loadOverview, type Overview } from "../measured/measured";
import { rankOf } from "../measured/ranks";
import type { MapOf } from "../site/data";
import { linkTo } from "../site/now";
import { amount, count } from "../site/words";
import { Pane } from "./details";

const SHOWN = 5;

export function HowDangerous({ name, on, maps }: { name: string; on: MapOf[]; maps: ReadonlyMap<number, MapOf> }) {
  const [overview, setOverview] = useState<Overview | null>(null);
  useEffect(() => void loadOverview().then(setOverview, console.error), []);
  if (!overview) return null;
  const rank = rankOf(overview.foes, name, SHOWN);
  const slug = rank?.map ?? on.find((it) => it.slug in overview.maps)?.slug;
  const map = [...maps.values()].find((it) => it.slug === slug);
  if (!slug || !map) return null;

  const { runs } = overview.maps[slug]!;
  const played = `In ${count(runs, "simulated run")} of ${map.name}`;
  const words = !rank
    ? `${played}, it killed nobody.`
    : rank.before === 0
      ? `${played}, no other kind of foe killed more of the party.`
      : `${played}, ${rank.before === 1 ? "only one kind of foe" : `${rank.before} kinds of foes`} killed more of the party.`;
  const most = rank?.worst[0]?.[1] ?? 1;
  return (
    <Pane
      title="How dangerous it is"
      foot={rank && <a href={linkTo("vanquish-guide", slug)}>What helps on this map, in the vanquish guide</a>}
    >
      <p className="how-deadly">{words}</p>
      {rank && (
        <ul className="deaths-of">
          {rank.worst.map(([foe, deaths]) => (
            <li key={foe} className={foe === name ? "is-this" : ""}>
              <span>{foe}</span>
              <i style={{ "--part": `${(deaths / most) * 100}%` }} />
              <small>{amount(deaths)}</small>
            </li>
          ))}
        </ul>
      )}
    </Pane>
  );
}
