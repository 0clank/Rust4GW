// What kills teams on a map, what helps against it, and which teams clear it.

import type { ComponentChildren } from "preact";
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { capturesOf } from "../database/captures";
import { Line, useOutline } from "../database/details";
import { canCapture, foeRows } from "../database/model";
import { Bar } from "../site/bar";
import { Board } from "../site/board";
import type { Files, MapOf } from "../site/data";
import { linkTo, nameOfMap, readNow, setNow } from "../site/now";
import { isThere } from "../site/pages";
import { ClassTile, Sign, SkillTile, Tabs, useNarrow } from "../site/ui";
import { amount, count } from "../site/words";
import { linkToTeam, shortOf } from "../measured/links";
import { loadMeasured, loadOverview, type MeasuredMap, type MeasuredTeam, type Overview } from "../measured/measured";
import { adviceOf, namesOf, type Kinds } from "./advice";

type GuideFiles = Pick<Files, "maps" | "foes" | "runs">;

/** Teams that are shown, and skills of each danger. */
const TEAMS = 5;
const SKILLS = 3;

/** "25:00", with hours only if there are some. */
const clock = (seconds: number) => {
  const [hours, minutes, rest] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, Math.round(seconds) % 60];
  return `${hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}` : minutes}:${String(rest).padStart(2, "0")}`;
};
const minutes = (seconds: number) => `${Math.round(seconds / 60)} min`;

export const Classes = ({ of }: { of: string[] }) => (
  <span class="party">
    {of.map((it, at) => (
      <ClassTile key={at} of={it} />
    ))}
  </span>
);

export function Guide({ files, slug }: { files: GuideFiles; slug: string }) {
  const [measured, setMeasured] = useState<MeasuredMap | null | undefined>(undefined);
  const map = files.maps.maps.find((it) => it.slug === slug) ?? null;
  useEffect(() => {
    // The map of the bar, so that the guide is there with one click
    const now = readNow().map;
    if (slug === "" && now) {
      loadMeasured(now).then((it) => (it ? location.replace(linkTo("vanquish-guide", now)) : setMeasured(null)), () => setMeasured(null));
      return;
    }
    if (map) setNow({ map: map.slug, mode: "hard" });
    loadMeasured(slug).then(setMeasured, () => setMeasured(null));
  }, []);
  const bar = <Bar at="vanquish-guide" choose={(it) => it?.slug !== slug && location.assign(linkTo("vanquish-guide", it?.slug ?? null))} />;
  if (measured === undefined) return bar;
  return (
    <>
      {bar}
      {map && measured ? <OfMap files={files} map={map} measured={measured} /> : <AllMaps files={files} wanted={map} />}
    </>
  );
}

/** What one can read about. `wanted` is a map that cannot be played yet. */
function AllMaps({ files, wanted }: { files: GuideFiles; wanted: MapOf | null }) {
  const [overview, setOverview] = useState<Overview | null>(null);
  useEffect(() => void loadOverview().then(setOverview, console.error), []);
  const rows = files.maps.maps.flatMap((map) => {
    const own = overview?.maps[map.slug];
    return own ? [{ map, ...own }] : [];
  });
  rows.sort((a, b) => (a.map.region ?? "").localeCompare(b.map.region ?? "") || a.map.name.localeCompare(b.map.name));
  return (
    <main class="all-maps">
      <h1>Vanquish guide</h1>
      <p class="quiet">
        {wanted ? `${wanted.name} cannot be played in the simulation yet, because nobody has recorded all of its foes in hard mode. ` : ""}
        Choose a map, and see what kills teams there and what helps.
      </p>
      <section class="pane list" aria-label="Maps">
        <ul>
          {rows.map(({ map, runs, best, isPart }) => (
            <li key={map.id}>
              <a href={linkTo("vanquish-guide", map.slug)}>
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

type Tab = "dangers" | "teams" | "bring";

function OfMap({ files, map, measured }: { files: GuideFiles; map: MapOf; measured: MeasuredMap }) {
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("dangers");
  const [chosen, choose] = useState<number | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const { skills: known, foes } = files.foes;
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const skills = useMemo(() => new Map(known.map((it) => [it.name, it])), []);
  const kinds = useMemo(() => new Map(foes.map((it): [string, Kinds] => [it.name, { profession: it.profession, skills: it.skills.map(([at]) => known[at]!.name) }])), []);
  const bosses = useMemo(
    () =>
      foeRows({ ...files.foes, foes: foes.filter((it) => it.boss) }, maps, "hard")
        .filter((row) => canCapture(row) && capturesOf(row, maps, true).some((it) => it.map === map))
        .flatMap(({ foe, elites }) => elites.map((skill) => ({ foe, skill }))),
    [],
  );
  useEffect(() => void (document.title = `${map.name} - Vanquish guide - Rust4GW`), []);

  const { dangers, teams, runs, helps, isPart } = measured;
  const best = teams[0]!;
  const good = teams.filter((it) => it.cleared * 2 > it.runs).slice(0, TEAMS);
  const recorded = files.runs.runs.filter((it) => it.map === map.id);
  const inGame = recorded.reduce((sum, it) => sum + it.seconds, 0) / recorded.length;
  const most = dangers[0]?.deaths ?? 1;
  const pick = (at: number) => {
    choose(at);
    list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  };
  const chip = (name: string) => {
    const skill = skills.get(name);
    return skill && <SkillTile key={name} {...skill} title={name} />;
  };

  const dangerList = (
    <ol ref={list} class="dangers">
      {dangers.map((danger, at) => {
        const { name, others } = namesOf(danger);
        const { does, helps } = adviceOf(danger, skills, kinds);
        return (
          <li key={danger.group}>
            <button type="button" aria-pressed={at === chosen} onClick={() => choose(at === chosen ? null : at)}>
              <span class="pin">{at + 1}</span>
              <span class="who">
                <b>{name}</b>
                <small>{others}</small>
              </span>
              <span class="tiles">{danger.skills.filter(([name]) => name !== "").slice(0, SKILLS).map(([name]) => chip(name))}</span>
              <span class="does">{does}</span>
              <span class="helps">{helps}</span>
              <span class="bar" style={{ "--part": `${(danger.deaths / most) * 100}%` }} />
              <small class="deaths">{count(danger.deaths, "death")}</small>
            </button>
          </li>
        );
      })}
      {dangers.length === 0 && <li class="empty">Nobody has died here in the simulation.</li>}
    </ol>
  );
  const teamList = (
    <Pane title="Teams that clear it" more={good.length > 0 ? `${teams.filter((it) => it.cleared * 2 > it.runs).length} of ${teams.length}` : undefined}>
      {good.length > 0 ? (
        <ul class="teams">
          {good.map((it) => (
            <TeamLine key={it.key} team={it} map={map} />
          ))}
        </ul>
      ) : (
        <p class="empty">None of the {teams.length} teams clears it more often than not.</p>
      )}
    </Pane>
  );
  const bring = (
    <Pane title="What winning teams bring">
      {helps.length > 0 ? (
        <ul class="links">
          {helps.map((it) => (
            <Line key={it.skill} picture={chip(it.skill) ?? <SkillTile name={it.skill} profession={null} elite={false} />} name={it.skill} about={`${Math.round(it.with * 100)}% clear it with it, ${Math.round(it.without * 100)}% without`} />
          ))}
        </ul>
      ) : (
        <p class="empty">{isPart ? "Nobody clears it, so there is nothing to compare." : "No skill makes a difference here."}</p>
      )}
    </Pane>
  );
  const elites = bosses.length > 0 && (
    <Pane title="Elites here" more={count(new Set(bosses.map((it) => it.foe)).size, "boss", "bosses")}>
      <ul class="links">
        {bosses.map((it) => (
          <Line key={`${it.foe.slug} ${it.skill.name}`} href={linkTo("foes", it.foe.slug)} picture={<SkillTile {...it.skill} />} name={it.foe.name} about={it.skill.name} />
        ))}
      </ul>
    </Pane>
  );
  const board = <DangerMap map={map} measured={measured} chosen={chosen} pick={pick} />;
  const foesHere = map.foes.hard;
  const part = isPart && <p class="note">Only a part of this map is recorded. So nobody can clear it in the simulation, and these are only the dangers of that part.</p>;

  if (isNarrow) {
    return (
      <main class="guide is-narrow">
        {tab === "dangers" ? (
          <div class="scrolls">
            <div class="map-part">{board}</div>
            <ul class="figures">
              <li>
                <b>{best.seconds ? minutes(best.seconds) : "nobody"}</b>
                {best.seconds ? "best team" : "clears it"}
              </li>
              <li>
                <b>{amount(foesHere)}</b>
                foes
              </li>
              <li>
                <b>{new Set(bosses.map((it) => it.foe)).size}</b>
                bosses
              </li>
            </ul>
            {part}
            {dangerList}
          </div>
        ) : (
          <div class="scrolls">
            {tab === "teams" ? teamList : bring}
            {tab === "teams" && elites}
          </div>
        )}
        <Tabs tabs={[["dangers", "Dangers"], ["teams", "Teams"], ["bring", "What to bring"]]} at={tab} show={setTab} />
      </main>
    );
  }
  return (
    <main class="guide">
      <div class="top">
        <h1>{nameOfMap(map)}</h1>
        <span class="quiet">{[map.region, `about ${count(foesHere, "foe")}`, measured.party < 8 ? `parties of up to ${measured.party}` : ""].filter(Boolean).join(", ")}</span>
        <div class="buttons">
          <a class="button" href={linkTo("map-viewer", null, { map: map.slug, mode: "hard" })}>
            <Sign of="map" />
            Map viewer
          </a>
          {isThere("team-finder") && (
            <a class="button is-main" href={linkTo("team-finder", null, { map: map.slug, mode: "hard" })}>
              <Sign of="cup" />
              Find a team for my heroes
            </a>
          )}
        </div>
      </div>
      <section class="pane" aria-label="Map">
        {board}
      </section>
      <section class="pane" aria-label="Dangers">
        <div class="head">
          <h2>What kills teams here</h2>
          <small>{`in ${count(runs, "simulated run")}`}</small>
        </div>
        {part}
        {dangerList}
      </section>
      <div class="column">
        <Pane title="How long">
          <ul class="figures">
            <li>
              <b>{best.seconds ? minutes(best.seconds) : "nobody"}</b>
              {best.seconds ? "best team, simulated" : "clears it in the simulation"}
            </li>
            {recorded.length > 0 && (
              <li>
                <b>{minutes(inGame)}</b>
                {recorded.length === 1 ? "recorded once in the game" : `recorded ${recorded.length} times in the game`}
              </li>
            )}
          </ul>
        </Pane>
        {teamList}
        {bring}
        {elites}
      </div>
    </main>
  );
}

const Pane = ({ title, more, children }: { title: string; more?: string; children: ComponentChildren }) => (
  <section class="pane">
    <div class="head">
      <h2>{title}</h2>
      {more && <small>{more}</small>}
    </div>
    {children}
  </section>
);

function TeamLine({ team, map }: { team: MeasuredTeam; map: MapOf }) {
  return (
    <li>
      <a href={linkToTeam(team, map.slug)} title="Open it in the build editor">
        <b>{shortOf(team.name)}</b>
        <Classes of={team.classes} />
        <span>{team.seconds && clock(team.seconds)}</span>
        <small>{`${team.cleared} of ${count(team.runs, "run")}, ${team.deaths === 0 ? "nobody died" : `${count(team.deaths, "death")} in each`}`}</small>
      </a>
    </li>
  );
}

/** The dangers with their numbers, and the way of the fastest run. */
function DangerMap({ map, measured: { dangers, way }, chosen, pick }: { map: MapOf; measured: MeasuredMap; chosen: number | null; pick: (at: number) => void }) {
  const outline = useOutline(map.id, map.hasGround);
  const ground = useMemo(
    () =>
      outline && (
        <>
          <path class="ground" d={outline.path} />
          {way.length > 1 && <path class="way" d={`M${way.map((it) => it.join(" ")).join("L")}`} />}
        </>
      ),
    [outline],
  );
  if (!outline) return <div class="board" />;
  const press = (x: number, y: number, unit: number) => {
    const [first] = dangers.map(({ at }, index) => ({ index, away: Math.hypot(at[0] - x, at[1] - y) / unit })).sort((a, b) => a.away - b.away);
    if (first && first.away < 24) pick(first.index);
  };
  return (
    <Board
      label={`${map.name} with its ${count(dangers.length, "danger")} and the way of the fastest run`}
      area={outline}
      ground={ground}
      press={press}
      marks={(place) => (
        <>
          {way[0] && (
            <g class="start" transform={`translate(${place.at(...way[0]).map(Math.round).join(" ")})`}>
              <circle r={11} />
              <text y={5}>S</text>
            </g>
          )}
          {/* The first one lies on top */}
          {dangers.map((danger, at) => ({ danger, at })).reverse().sort((a, b) => Number(a.at === chosen) - Number(b.at === chosen)).map(({ danger, at }) => (
            <g key={danger.group} class={at === chosen ? "danger is-chosen" : "danger"} transform={`translate(${place.at(...danger.at).map(Math.round).join(" ")})`}>
              <circle r={13} />
              <text y={5}>{at + 1}</text>
            </g>
          ))}
        </>
      )}
    >
      {way.length > 1 && <p class="legend">The line is the way of the fastest run, from S.</p>}
    </Board>
  );
}

