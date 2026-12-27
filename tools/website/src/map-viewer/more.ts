// What the other pages know about a map, for the list beside it.

import type { MeasuredMap, Overview } from "../measured/measured";
import { shortOf } from "../measured/links";
import { linkTo } from "../site/now";
import { count } from "../site/words";

export interface More {
  title: string;
  about: string;
  link: string;
}

/** `map` is its part of an address. `own` is what the simulation found out about it, if somebody has let it play there. */
export function moreAbout(map: string, own: Overview["maps"][string] | null, all: MeasuredMap | null): More[] {
  const more: More[] = [];
  if (own && all) {
    const dangers = all.dangers.length;
    const { name, cleared, runs } = own.best;
    const clearing = all.teams.filter((it) => it.cleared === it.runs).length;
    more.push({
      title: "Vanquish guide",
      about: dangers === 1 ? "The group that kills most teams" : dangers > 1 ? `The ${dangers} groups that kill most teams` : "The best way, and what to bring",
      link: linkTo("vanquish-guide", map),
    });
    more.push({
      title: "Team finder",
      about: clearing > 1 ? `${count(clearing, "team")} always clear it` : own.isPart ? "Only a part of this map is known" : `${shortOf(name)}: cleared in ${cleared} of ${count(runs, "run")}`,
      link: linkTo("team-finder", null, { map, mode: "hard" }),
    });
  }
  more.push({ title: "Route planner", about: "Draw a way and let your team walk it", link: linkTo("route-planner", null, { map }) });
  return more;
}
