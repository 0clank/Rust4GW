// The maps and missions that were measured, for whoever has not chosen one yet, and what several pages show of a team.

import { useEffect, useState, type ReactNode } from "react";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import { ClassTile } from "../site/ui";
import { count } from "../site/words";
import { loadMissions, loadOverview, type MeasuredMission, type Overview } from "./measured";

export const minutes = (seconds: number) => `${Math.round(seconds / 60)} min`;

export const Classes = ({ of }: { of: string[] }) => (
  <span className="party">
    {of.map((it, at) => (
      <ClassTile key={at} of={it} />
    ))}
  </span>
);

/** Why nothing can be played on a map, and what to do about it. */
export const NotRecorded = ({ map }: { map: MapOf }) => (
  <>
    {map.name} cannot be played in the simulation yet, because nobody has recorded its foes in hard mode. <a href="/recordings">Send in a recording</a> to change that.{" "}
  </>
);

export function MeasuredMaps({ name, maps, children }: { name: string; maps: MapOf[]; children: ReactNode }) {
  const [overview, setOverview] = useState<Overview | null>(null);
  const [missions, setMissions] = useState<MeasuredMission[]>([]);
  useEffect(() => {
    loadOverview().then(setOverview, console.error);
    loadMissions().then(setMissions, console.error);
  }, []);
  const rows = maps.flatMap((map) => {
    const mission = missions.find((it) => it.slug === map.slug && it.mode === "hard");
    const own: Overview["maps"][string] | undefined = overview?.maps[map.slug] ?? (mission && { ...mission, best: mission.teams[0]! });
    return own ? [{ map, ...own }] : [];
  });
  rows.sort((a, b) => (a.map.region ?? "").localeCompare(b.map.region ?? "") || a.map.name.localeCompare(b.map.name));
  return (
    <main className="all-maps">
      <h1>{name}</h1>
      <p className="quiet">{children}</p>
      <section className="pane list" aria-label="Maps">
        <ul>
          {rows.map(({ map, runs, best, isPart }) => (
            <li key={map.id}>
              <a href={linkTo("team-finder", null, { map: map.slug, mode: "hard" })}>
                <span>
                  <b>{nameOfMap(map)}</b>
                  <small>{map.region}</small>
                </span>
                <Classes of={best.classes} />
                <i>{best.seconds ? minutes(best.seconds) : isPart ? "only a part" : "nobody does it"}</i>
                <small className="runs">{count(runs, "run")}</small>
              </a>
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}
