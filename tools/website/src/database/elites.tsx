// Which bosses have the elite skills that somebody wants, and the shortest tour to get them all: /foes?elite=my-team

import type { ComponentChildren } from "preact";
import { useEffect, useMemo, useState } from "preact/hooks";
import { around, Board, Dots, type Area, type Point } from "../site/board";
import { TEAM } from "../site/bar";
import { slugOf, type MapOf, type Outline, type SkillOf } from "../site/data";
import { loadOutlines } from "../site/load";
import { keep, linkTo, nameOfMap, readKept, readOpen } from "../site/now";
import { isThere } from "../site/pages";
import { SkillTile, useNarrow } from "../site/ui";
import { capital, count } from "../site/words";
import { capturesOf, COSTS, type Capture } from "./captures";
import { Classes, Lines, ListPage, modeChip, Part, usePlaces, type Chip, type Chosen } from "./frame";
import type { FoeFiles } from "./foes";
import { canCapture, isAt, says, type FoeRow } from "./model";
import { shortestTour } from "./tour";
import { listed } from "./words";

/** A mission takes longer than a walk from an outpost. */
const MISSION = 1;

export type EliteChoice = "my-team" | "missing" | "all";
const NAMES: Record<EliteChoice, string> = { "my-team": "For my team", missing: "I don't have yet", all: "All" };

/** The part of the ticks that other pages read as well: the slugs of the skills. */
export const OWNED = "site.elites";
export const readOwned = (): Set<string> => {
  const kept = readKept(OWNED);
  return new Set(Array.isArray(kept) ? kept.map(String) : []);
};

interface Group {
  skill: SkillOf;
  slug: string;
  captures: Capture[];
}

interface Stop {
  map: MapOf;
  groups: Group[];
}

/** The maps of the tour, those of one continent together, and what to capture on each. */
function tourOf(groups: Group[]): Stop[] {
  const offers = groups.map(({ captures }) => captures.map(({ map, when }) => ({ map: map.id, cost: COSTS[when] + (map.what === "area" ? 0 : MISSION) })));
  const maps = new Set(shortestTour(offers));
  const stops = new Map<number, Stop>();
  for (const group of groups) {
    const [best] = group.captures.filter((it) => maps.has(it.map.id)).sort((a, b) => COSTS[a.when] - COSTS[b.when]);
    if (!best) continue;
    const stop = stops.get(best.map.id) ?? { map: best.map, groups: [] };
    stop.groups.push(group);
    stops.set(best.map.id, stop);
  }
  const most = new Map<string | null, number>();
  for (const { map, groups } of stops.values()) most.set(map.continent, (most.get(map.continent) ?? 0) + groups.length);
  return [...stops.values()].sort(
    (a, b) =>
      most.get(b.map.continent)! - most.get(a.map.continent)! ||
      (a.map.continent ?? "").localeCompare(b.map.continent ?? "") ||
      b.groups.length - a.groups.length ||
      a.map.name.localeCompare(b.map.name),
  );
}

const CONTINENTS: [key: string, name: string][] = [
  ["tyria", "Tyria"],
  ["cantha", "Cantha"],
  ["elona", "Elona"],
  ["torment", "Realm of Torment"],
  ["mists", "The Mists"],
];
const nameOfContinent = (key: string | null) => CONTINENTS.find(([it]) => it === key)?.[1] ?? "other places";

type Tab = "list" | "map" | "tour";

export function ElitesPage(props: { files: FoeFiles; rows: FoeRow[]; maps: ReadonlyMap<number, MapOf>; chosen: Chosen; show: ComponentChildren }) {
  const { files, rows, maps, chosen } = props;
  const { address, set } = chosen;
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("list");
  const [owned, setOwned] = useState(readOwned);
  const byPlace = usePlaces(chosen, files.maps.maps);
  const isHard = chosen.mode === "hard";

  const given = address.get("elite");
  const which: EliteChoice = given === "my-team" || given === "missing" ? given : "all";
  const profession = address.get("class");
  const when = address.get("when");
  const most = COSTS[when === "always" || when === "quests" ? when : "seldom"];

  const [team, setTeam] = useState(readOpen);
  useEffect(() => {
    const change = () => setTeam(readOpen());
    addEventListener(TEAM, change);
    return () => removeEventListener(TEAM, change);
  }, []);
  const ofTeam = useMemo(() => {
    const byId = new Map(files.start.skills.map(([id, name, , elite]) => [id, elite ? slugOf(name) : null]));
    return new Set((team?.members ?? []).flatMap((it) => it.skills).flatMap((it) => byId.get(it) ?? []));
  }, [team]);

  const all = useMemo(() => {
    const groups = new Map<string, Group>();
    for (const row of rows.filter(canCapture)) {
      const captures = capturesOf(row, maps, isHard);
      for (const skill of row.elites) {
        const slug = slugOf(skill.name);
        const group = groups.get(slug) ?? { skill, slug, captures: [] };
        group.captures.push(...captures);
        groups.set(slug, group);
      }
    }
    return [...groups.values()].sort((a, b) => a.skill.name.replace(/^\W+/, "").localeCompare(b.skill.name.replace(/^\W+/, "")));
  }, [rows, isHard]);

  const skill = address.get("skill");
  const { wanted } = byPlace;
  const groups = useMemo(() => {
    const isIn = (it: Group) => (which === "my-team" ? ofTeam.has(it.slug) : which === "missing" ? !owned.has(it.slug) : true);
    return all.flatMap((group) => {
      if (!isIn(group) || (skill !== null && group.slug !== skill)) return [];
      if (profession !== null && group.skill.profession !== profession) return [];
      const captures = group.captures.filter(
        ({ row, map, when }) =>
          COSTS[when] <= most &&
          isAt({ regions: new Set([map.region ?? ""]), campaigns: new Set([map.campaign ?? ""]), maps: new Set([map.id]) }, wanted) &&
          says(chosen.text, group.skill.name, row.foe.name, map.name),
      );
      return captures.length > 0 ? [{ ...group, captures }] : [];
    });
  }, [all, which, ofTeam, owned, skill, profession, most, chosen.text, wanted.campaign, wanted.region, wanted.map]);

  // One does not go for what one has
  const stops = useMemo(() => tourOf(groups.filter((it) => !owned.has(it.slug))), [groups, owned]);
  const numbers = new Map(stops.map(({ map }, at) => [map.id, at + 1]));
  const isOnTour = (group: Group, { map }: Capture) => stops.some((it) => it.map.id === map.id && it.groups.some((other) => other.slug === group.slug));

  const shown = CONTINENTS.filter(([key]) => groups.some((it) => it.captures.some(({ map }) => map.continent === key)));
  const continent = shown.find(([key]) => key === address.get("continent"))?.[0] ?? stops[0]?.map.continent ?? shown[0]?.[0] ?? "tyria";

  const tick = (slug: string, is: boolean) => {
    const next = new Set(owned);
    if (is) next.add(slug);
    else next.delete(slug);
    setOwned(next);
    keep(OWNED, [...next]);
  };

  const bosses = new Set(groups.flatMap((it) => it.captures.map(({ row }) => row.foe.slug))).size;
  const chips: Chip[] = [
    { name: "Elite to capture", clear: { elite: null, when: null, continent: null, skill: null } },
    ...(which === "all" ? [] : [{ name: NAMES[which], clear: { elite: "all" } }]),
    ...(skill ? [{ name: all.find((it) => it.slug === skill)?.skill.name ?? skill, clear: { skill: null } }] : []),
    ...(profession ? [{ name: capital(profession), clear: { class: null } }] : []),
    ...byPlace.chips,
    ...(most === COSTS.seldom ? [] : [{ name: most === 0 ? "Always there" : "Without seldom ones", clear: { when: null } }]),
    ...modeChip(chosen),
  ];

  const empty =
    which === "my-team" && !team
      ? "There is no team of yours yet. Put one together in the build editor, or choose all elites."
      : which === "my-team" && ofTeam.size === 0
        ? "Your team has no elite skills."
        : which === "missing" && owned.size >= all.length
          ? "You have them all!"
          : "No boss is like that. Take a filter away.";

  const list = (
    <section class="pane list elites" aria-label="Elite skills">
      <div class="rows">
        {groups.length === 0 ? (
          <p class="empty">{empty}</p>
        ) : (
          <table>
            {!isNarrow && (
              <thead>
                <tr>
                  <th />
                  <th>Captured from</th>
                  <th>Map</th>
                  <th>When</th>
                  <th class="number">Tour</th>
                </tr>
              </thead>
            )}
            {groups.map((group) => (
              <GroupRows key={group.slug} group={group} continent={continent} isNarrow={isNarrow} isOwned={owned.has(group.slug)} tick={tick} isOnTour={(it) => isOnTour(group, it)} numbers={numbers} />
            ))}
          </table>
        )}
      </div>
      {!isNarrow && (
        <footer>
          <span>A click on a boss opens the map viewer at its place.</span>
        </footer>
      )}
    </section>
  );
  const map = <ElitesMap groups={groups} all={all} maps={files.maps.maps} continent={continent} shown={shown} show={(key) => set({ continent: key })} stops={stops} owned={owned} />;
  const tour = <Tour stops={stops} wanted={groups.filter((it) => !owned.has(it.slug)).length} />;

  return (
    <ListPage
      title="Foes"
      hint="Elite skill, boss or map"
      chosen={chosen}
      chips={chips}
      counted={`${count(bosses, "boss", "bosses")}, ${count(groups.length, "elite skill")}`}
      show={`Show ${count(groups.length, "elite skill")}`}
      note={isThere("team-finder") ? "The team finder can leave out teams that need an elite you don't have." : "What you tick as yours is kept in this browser."}
      filters={
        <>
          {props.show}
          <Part name="Which elites">
            <Lines
              options={[
                { value: "my-team", name: NAMES["my-team"], count: ofTeam.size },
                { value: "missing", name: NAMES.missing, count: all.filter((it) => !owned.has(it.slug)).length },
                { value: "all", name: NAMES.all, count: all.length },
              ]}
              value={which}
              choose={(value) => set({ elite: value, skill: null })}
            />
          </Part>
          <Part name="Class of the skill">
            <Classes value={profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Where">
            {byPlace.choices}
            {byPlace.mine}
          </Part>
          <Part name="When">
            <Lines
              options={[
                { value: "always", name: "Always there" },
                { value: "quests", name: "Also during quests" },
                { value: null, name: "Also seldom ones" },
              ]}
              value={when === "always" || when === "quests" ? when : null}
              choose={(value) => set({ when: value })}
            />
          </Part>
        </>
      }
    >
      {isNarrow ? (
        <>
          {tab === "list" ? list : tab === "map" ? <section class="pane wide-map">{map}</section> : <section class="pane">{tour}</section>}
          <Tabs tabs={[["list", "List"], ["map", "Map"], ["tour", "Tour"]]} at={tab} show={setTab} />
        </>
      ) : (
        <>
          {list}
          <div class="beside">
            <section class="pane">{map}</section>
            <section class="pane">{tour}</section>
          </div>
        </>
      )}
    </ListPage>
  );
}

/** Parts of a page on a phone, one at a time, with buttons at the bottom. */
export function Tabs<T extends string>({ tabs, at, show }: { tabs: [key: T, name: string][]; at: T; show: (key: T) => void }) {
  return (
    <nav class="tabs" aria-label="Parts of this page">
      {tabs.map(([key, name]) => (
        <button key={key} type="button" aria-pressed={key === at} onClick={() => show(key)}>
          {name}
        </button>
      ))}
    </nav>
  );
}

const Stopped = ({ number }: { number: number }) => <span class="stop">{number}</span>;

/** More places than these are behind a button. */
const FIRST = 2;

function GroupRows(props: {
  group: Group;
  continent: string;
  isNarrow: boolean;
  isOwned: boolean;
  tick: (slug: string, is: boolean) => void;
  isOnTour: (capture: Capture) => boolean;
  numbers: ReadonlyMap<number, number>;
}) {
  const { group, continent, isNarrow, isOwned, isOnTour, numbers } = props;
  const { skill, slug, captures } = group;
  const [isOpen, setOpen] = useState(false);
  const inOrder = [...captures].sort((a, b) => Number(isOnTour(b)) - Number(isOnTour(a)) || COSTS[a.when] - COSTS[b.when] || a.map.name.localeCompare(b.map.name));
  const near = inOrder.filter((it) => isOnTour(it) || it.map.continent === continent);
  const first = near.length > 0 ? near.slice(0, FIRST + 1) : inOrder.slice(0, FIRST);
  const more = inOrder.filter((it) => !first.includes(it));
  const elsewhere = [...new Set(more.map((it) => nameOfContinent(it.map.continent)))];
  const link = ({ row, map }: Capture) => linkTo("map-viewer", null, { foe: row.foe.slug, map: map.slug });
  const head = (
    <span class="named">
      <SkillTile {...skill} />
      <b>{skill.name}</b>
      {more.length > 0 && (
        <button type="button" class="bare quiet" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          {isOpen ? "fewer places" : `${count(more.length, "more place")} in ${listed(elsewhere)}`}
        </button>
      )}
    </span>
  );
  const have = (
    <label class="check">
      <input type="checkbox" checked={isOwned} onChange={(event) => props.tick(slug, event.currentTarget.checked)} />
      Have it
    </label>
  );
  const rows = isOpen ? [...first, ...more] : first;
  return (
    <tbody class={isOwned ? "is-owned" : undefined}>
      <tr class="skill">
        <th scope="rowgroup" colSpan={isNarrow ? 1 : 4}>
          {head}
        </th>
        <td>{have}</td>
      </tr>
      {rows.map((it) => {
        const number = isOnTour(it) ? numbers.get(it.map.id) : undefined;
        return (
          <tr key={`${it.row.foe.slug} ${it.map.id}`} onClick={(event) => (event.target as Element).closest("a") || location.assign(link(it))}>
            {isNarrow ? (
              <td>
                <a class="bare" href={link(it)}>
                  {it.row.foe.name}
                </a>
                <small>{`${nameOfMap(it.map)}, ${it.words}`}</small>
              </td>
            ) : (
              <>
                <td />
                <td>
                  <a class="bare" href={link(it)}>
                    {it.row.foe.name}
                  </a>
                </td>
                <td>{nameOfMap(it.map)}</td>
                <td class="quiet">{it.words}</td>
              </>
            )}
            <td class="number">{number !== undefined && <Stopped number={number} />}</td>
          </tr>
        );
      })}
    </tbody>
  );
}

/** Where a capture is on its continent. */
const onContinent = ({ map, at }: Capture, ground: Outline | undefined): Point | null => {
  if (!map.at) return null;
  // Without a place of its own it is shown in the middle of its map
  const [x, y] = at ?? (ground ? [(ground.west + ground.east) / 2, (ground.south + ground.north) / 2] : [0, 0]);
  return [x + map.at[0], y + map.at[1]];
};

function ElitesMap(props: {
  groups: Group[];
  all: Group[];
  maps: MapOf[];
  continent: string;
  shown: [key: string, name: string][];
  show: (key: string) => void;
  stops: Stop[];
  owned: ReadonlySet<string>;
}) {
  const { groups, all, continent, stops, owned } = props;
  const [grounds, setGrounds] = useState<Partial<Record<number, Outline>> | null>(null);
  useEffect(() => {
    let isGone = false;
    setGrounds(null);
    loadOutlines(continent).then((it) => isGone || setGrounds(it), () => isGone || setGrounds({}));
    return () => {
      isGone = true;
    };
  }, [continent]);
  const here = useMemo(
    () => (grounds ? props.maps.filter((it) => it.continent === continent && it.at && grounds[it.id]) : []),
    [grounds, continent],
  );
  const area = useMemo<Area>(
    () =>
      around(
        here.map(({ id, at }) => {
          const { west, south, east, north } = grounds![id]!;
          return { west: west + at![0], south: south + at![1], east: east + at![0], north: north + at![1] };
        }),
      ) ?? { west: 0, south: 0, east: 1, north: 1 },
    [here],
  );
  const pointsOf = (some: Group[]) => some.flatMap((it) => it.captures.filter(({ map }) => map.continent === continent)).flatMap((it) => [onContinent(it, grounds?.[it.map.id])].filter((at) => at !== null));
  const others = useMemo(() => pointsOf(all), [all, grounds]);
  const wanted = useMemo(() => pointsOf(groups.filter((it) => !owned.has(it.slug))), [groups, owned, grounds]);
  const ground = useMemo(
    () => (
      <>
        {here.map(({ id, at }) => (
          <path key={id} class="ground is-dim" transform={`translate(${at![0]} ${at![1]})`} d={grounds![id]!.path} />
        ))}
        <Dots at={others} kind="other" />
        <Dots at={wanted} kind="white" />
      </>
    ),
    [here, others, wanted],
  );
  const pins = stops.flatMap(({ map, groups }, at) => {
    if (map.continent !== continent) return [];
    const [own] = groups.flatMap((it) => it.captures.filter((capture) => capture.map.id === map.id)).sort((a, b) => COSTS[a.when] - COSTS[b.when]);
    const place = own && onContinent(own, grounds?.[map.id]);
    return place ? [{ number: at + 1, map, place }] : [];
  });
  return (
    <Board
      label={`Where the bosses are in ${nameOfContinent(continent)}`}
      area={area}
      ground={ground}
      marks={({ at, width }) =>
        pins.map(({ number, map, place }) => {
          const [left, top] = at(...place);
          return (
            <g key={map.id} transform={`translate(${Math.round(left)} ${Math.round(top)})`}>
              <path class="pin" d="M0 0-6-9h12z" />
              <circle class="pin" cy={-17} r={10} />
              <text class="pin-number" y={-13}>
                {number}
              </text>
              <text x={left > width - 150 ? -14 : 14} y={-12} text-anchor={left > width - 150 ? "end" : undefined}>
                {map.name}
              </text>
            </g>
          );
        })
      }
    >
      <div class="toggles board-top">
        {props.shown.map(([key, name]) => (
          <button key={key} type="button" aria-pressed={key === continent} onClick={() => props.show(key)}>
            {name}
          </button>
        ))}
      </div>
      <ul class="legend">
        <li class="is-gold">on your tour</li>
        <li class="is-white">another place for it</li>
        <li class="is-other">other elites</li>
      </ul>
    </Board>
  );
}

function Tour({ stops, wanted }: { stops: Stop[]; wanted: number }) {
  return (
    <>
      <div class="head">
        <h2>Shortest tour</h2>
        <small>{stops.length > 0 ? `${count(stops.length, "map")} for ${wanted === 1 ? "this elite" : `all ${wanted} elites`}` : "Nothing to get"}</small>
        {isThere("team-finder") && stops[0] && (
          <a class="last" href={linkTo("team-finder", null, { map: stops[0].map.slug })}>
            Find a team for it
          </a>
        )}
      </div>
      <ol class="stops">
        {stops.map(({ map, groups }, at) => (
          <li key={map.id}>
            <Stopped number={at + 1} />
            <a href={linkTo("map-viewer", null, { map: map.slug })}>
              <b>{nameOfMap(map)}</b>
              <small>{map.region ?? nameOfContinent(map.continent)}</small>
            </a>
            <span class="tiles">
              {groups.map(({ skill, slug }) => (
                <SkillTile key={slug} {...skill} title={skill.name} />
              ))}
            </span>
          </li>
        ))}
      </ol>
    </>
  );
}
