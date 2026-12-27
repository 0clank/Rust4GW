// The maps that were measured, for whoever has not chosen one yet, and what several pages show of a team.

import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import type { ToolKey } from "../site/pages";
import { ClassTile } from "../site/ui";
import { count } from "../site/words";
import { loadOverview, type Overview } from "./measured";

/** "25:00", with hours only if there are some. */
export function clock(seconds: number): string {
  const all = Math.round(seconds);
  const [hours, minutes, rest] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  return `${hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}` : minutes}:${String(rest).padStart(2, "0")}`;
}
export const minutes = (seconds: number) => `${Math.round(seconds / 60)} min`;

export const Classes = ({ of }: { of: string[] }) => (
  <span class="party">
    {of.map((it, at) => (
      <ClassTile key={at} of={it} />
    ))}
  </span>
);

export function MeasuredMaps({ name, maps, tool, children }: { name: string; maps: MapOf[]; tool: ToolKey; children: ComponentChildren }) {
  const [overview, setOverview] = useState<Overview | null>(null);
  useEffect(() => void loadOverview().then(setOverview, console.error), []);
  const rows = maps.flatMap((map) => {
    const own = overview?.maps[map.slug];
    return own ? [{ map, ...own }] : [];
  });
  rows.sort((a, b) => (a.map.region ?? "").localeCompare(b.map.region ?? "") || a.map.name.localeCompare(b.map.name));
  return (
    <main class="all-maps">
      <h1>{name}</h1>
      <p class="quiet">{children}</p>
      <section class="pane list" aria-label="Maps">
        <ul>
          {rows.map(({ map, runs, best, isPart }) => (
            <li key={map.id}>
              <a href={tool === "vanquish-guide" ? linkTo(tool, map.slug) : linkTo(tool, null, { map: map.slug, mode: "hard" })}>
                <span>
                  <b>{nameOfMap(map)}</b>
                  <small>{map.region}</small>
                </span>
                <Classes of={best.classes} />
                <i>{best.seconds ? minutes(best.seconds) : isPart ? "only a part" : "nobody clears it"}</i>
                <small class="runs">{count(runs, "run")}</small>
              </a>
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}
