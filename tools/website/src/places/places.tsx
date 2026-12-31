// The map viewer with one question: who drops this item, or where is this foe, this pet or this NPC. It only loads what it needs for that,
// so it is there at once. The map viewer with everything on a map is in the folder `map-viewer`.

import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Line, useOutline } from "../database/details";
import { dropKind, foeRows, npcRows, range, spotsIn } from "../database/model";
import { NpcTile } from "../database/npcs";
import { PetTile } from "../database/pets";
import { healthOf } from "../database/strength";
import { damageOf, DROP_KINDS, gives, kindOf, listed, seconds, several, some } from "../database/words";
import { useAddress } from "../site/address";
import { Bar } from "../site/bar";
import { around, Board, Dots, type Crowd, type Place, type Point } from "../site/board";
import { areaOf, CONTINENTS, inContinent, LyingGround, nameOfContinent, useContinent } from "../site/continent";
import type { Files, MapOf } from "../site/data";
import { linkTo, nameOfMap, setNow, useNow } from "../site/now";
import type { Question as Asked } from "../site/pages";
import { ClassTile, Icon, ItemTile, Portrait, SkillTile, Tabs, useNarrow } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { ACCENT, firstShown, placesOfFoe, placesOfNpc, placesOfPet, whoDrops, type Kind, type Sought, type Spot } from "./sought";

type PlaceFiles = Pick<Files, "maps" | "foes" | "items" | "npcs" | "pets">;

/** What is asked for, with everything that the page says about it. */
interface Question {
  sought: Sought;
  name: string;
  /** "Who drops", "All places of" */
  ask: string;
  tile: ReactNode;
  /** Its page in the database. */
  page: string;
  /** "foe" or "place" */
  unit: string;
  about: string;
  /** For the right side, below the list of kinds. */
  card: ReactNode;
  /** People who have to do with it, with the words beside their mark. */
  people: { name: string; words: string; href: string; spots: Spot[] }[];
  /** How the map begins, if the address does not say it. */
  prefersAll: boolean;
}

const spotsOfNpc = (npc: Files["npcs"]["npcs"][number]) => npc.spots.map(([map, x, y]): Spot => ({ map, x, y, words: "" }));

function useQuestion(files: PlaceFiles, asked: Asked, slug: string, here: MapOf | null): Question | null {
  const { mode } = useNow();
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const base = useMemo(() => {
    switch (asked) {
      case "drops": {
        const item = files.items.items.find((it) => it.slug === slug);
        return item && { asked, item, sought: whoDrops(item, files.foes, maps, mode) };
      }
      case "foe": {
        const foe = files.foes.foes.find((it) => it.slug === slug);
        return foe && { asked, foe, sought: placesOfFoe(foe, files.foes, maps, mode) };
      }
      case "pet": {
        const pet = files.pets.pets.find((it) => it.slug === slug);
        return pet && { asked, pet, sought: placesOfPet(pet, files.pets, maps) };
      }
      case "npc": {
        const npc = files.npcs.npcs.find((it) => it.slug === slug);
        return npc && { asked, npc, sought: placesOfNpc(npc, files.npcs, maps) };
      }
    }
  }, [asked, slug, mode]);
  if (!base) return null;
  const { sought } = base;
  const isHere = (spots: readonly (readonly [number, ...unknown[]])[]) => here !== null && spots.some(([map]) => map === here.id);
  switch (base.asked) {
    case "drops": {
      const { item } = base;
      const takers = item.taken.flatMap(([it]) => files.npcs.npcs.find((npc) => npc.slug === it) ?? []);
      const near = takers.filter((it) => isHere(it.spots));
      const [first] = takers;
      const cost = first?.wares.flatMap((it) => it.costs).find(([name]) => name === item.name)?.[1];
      return {
        sought,
        name: item.name,
        ask: "Who drops",
        tile: <ItemTile name={item.name} kind={item.kind} />,
        page: linkTo("items", item.slug),
        unit: "foe",
        about: DROP_KINDS[dropKind(item)].one,
        prefersAll: false,
        people: takers.map((npc) => ({ name: npc.name, words: `${npc.name} takes them`, href: linkTo("npcs", npc.slug), spots: spotsOfNpc(npc) })),
        card:
          takers.length > 0 ? (
            <p className="words">
              {`${count(takers.length, "collector")} ${takers.length === 1 ? "takes" : "take"} ${cost ? `${cost} of them` : "them"} for one thing.`}
              {near.length > 0 && (
                <>
                  {" "}
                  <b>{listed(near.map((it) => it.name))}</b>
                  {` ${near.length === 1 ? "stands" : "stand"} on this map.`}
                </>
              )}
            </p>
          ) : null,
      };
    }
    case "foe": {
      const { foe } = base;
      const [row] = foeRows({ ...files.foes, foes: [foe] }, maps, mode);
      const health = healthOf(foe, mode, files.foes.levels);
      const skills = [...foe.skills].map(([at]) => files.foes.skills[at]!).sort((a, b) => Number(b.elite) - Number(a.elite));
      return {
        sought,
        name: foe.name,
        ask: "All places of",
        tile: foe.profession ? <ClassTile of={foe.profession} /> : <Portrait file={foe.picture} sign={foe.boss ? "skull" : "user"} />,
        page: linkTo("foes", foe.slug),
        unit: "place",
        about: [foe.boss ? "Boss" : "", foe.profession ?? "", row!.levels.length > 0 ? `level ${range(row!.levels)}${mode === "hard" ? " in hard mode" : ""}` : ""].filter(Boolean).map((it, at) => (at === 0 ? capital(it) : it)).join(", "),
        prefersAll: true,
        people: [],
        card: (
          <>
            {health && (
              <dl className="facts">
                <div>
                  <dt>Health</dt>
                  <dd>{`${health.isGuess ? "about " : ""}${amount(health.health)}`}</dd>
                </div>
              </dl>
            )}
            {skills.length > 0 && (
              <>
                <h3>Skills</h3>
                <div className="tiles">
                  {skills.map((it) => (
                    <SkillTile key={it.name} {...it} title={it.name} />
                  ))}
                </div>
              </>
            )}
            {foe.drops.length > 0 && (
              <>
                <h3>Drops</h3>
                <ul className="links">
                  {[...new Set(foe.drops.map(([name]) => name))].slice(0, 8).map((name) => {
                    const item = files.items.items.find((it) => it.name === name);
                    return <Line key={name} href={item && linkTo("map-viewer", null, { drops: item.slug, mode })} picture={<ItemTile name={name} kind={item?.kind} />} name={name} />;
                  })}
                </ul>
              </>
            )}
          </>
        ),
      };
    }
    case "pet": {
      const { pet } = base;
      const tamers = npcRows(files.npcs.npcs.filter((it) => it.kind === "pets"), files.npcs.places, maps);
      const on = new Set(sought.on.map((it) => it.map.id));
      const near = tamers.find((it) => here !== null && it.where.maps.has(here.id)) ?? tamers.find((it) => [...it.where.maps].some((map) => on.has(map))) ?? null;
      return {
        sought,
        name: pet.name,
        ask: "All places of",
        tile: <PetTile pet={pet} />,
        page: linkTo("pets", pet.slug),
        unit: "place",
        about: `${capital(pet.family)}, level ${[...new Set([...pet.places, ...pet.spots].map(([, level]) => level))].sort((a, b) => a - b).join(" or ")}`,
        prefersAll: true,
        people: tamers.map(({ npc }) => ({ name: npc.name, words: `${npc.name}, pet tamer`, href: linkTo("npcs", npc.slug), spots: spotsOfNpc(npc) })),
        card: (
          <dl className="facts">
            <div>
              <dt>Damage</dt>
              <dd>{damageOf(pet)}</dd>
            </div>
            <div>
              <dt>Attacks every</dt>
              <dd>{seconds(pet.attackTime)}</dd>
            </div>
            {near && (
              <div>
                <dt>Pet tamer near it</dt>
                <dd>{`${near.npc.name}, in ${near.names[0]}`}</dd>
              </div>
            )}
          </dl>
        ),
      };
    }
    case "npc": {
      const { npc } = base;
      const [row] = npcRows([npc], files.npcs.places, maps);
      const wanted = row!.takes?.[0];
      const item = wanted === undefined ? undefined : files.items.items.find((it) => it.name === wanted);
      const given = gives(npc);
      return {
        sought,
        name: npc.name,
        ask: "Where to find",
        tile: <NpcTile npc={npc} />,
        page: linkTo("npcs", npc.slug),
        unit: "place",
        about: [kindOf(npc).one || "NPC", some(row!.names, 1)].join(", "),
        prefersAll: false,
        people: [],
        card: (
          <>
            {row!.takes && (
              <ul className="links">
                <Line href={item && linkTo("map-viewer", null, { drops: item.slug, map: here?.slug, mode })} picture={<ItemTile name={row!.takes[0]} kind={item?.kind} />} name={`Takes ${several(row!.takes[1], row!.takes[0])}`} about="Show who drops them" />
              </ul>
            )}
            {given && <p className="words">{`Gives ${given}.`}</p>}
          </>
        ),
      };
    }
  }
}

/** Pixels around a click in which a dot is meant. */
const NEAR = 16;

interface Picked {
  at: Point;
  words: string;
}

/** About the width of a letter in the name of a map. */
const LETTER = 8;

/** Without the names of maps that would lie on another one. The first ones stay. */
function apart(place: Place, all: { at: Point; words: string }[]) {
  const taken: [left: number, top: number, half: number][] = [];
  return all.filter(({ at, words }) => {
    const [left, top] = place.at(...at);
    const half = (words.length * LETTER) / 2;
    if (taken.some((it) => Math.abs(it[0] - left) < it[2] + half && Math.abs(it[1] - top) < 18)) return false;
    taken.push([left, top, half]);
    return true;
  });
}

/** Names with a background, at their places. */
function Marks({ place, all }: { place: Place; all: { at: Point; words: string; kind: "person" | "boss" | "picked" | "map" }[] }) {
  return (
    <>
      {all.map(({ at, words, kind }) => {
        const [left, top] = place.at(...at);
        if (left < -200 || top < -50 || left > place.width + 200 || top > place.height + 50) return null;
        const isLate = left > place.width - 130;
        return (
          <g key={`${kind} ${words} ${at.join(" ")}`} className={`mark is-${kind}`} transform={`translate(${Math.round(left)} ${Math.round(top)})`}>
            {kind === "person" && <path className="person" d="M0-7 7 0 0 7-7 0z" />}
            {kind === "picked" && <circle r={8} />}
            <text x={kind === "map" ? 0 : isLate ? -12 : 12} y={5} textAnchor={kind === "map" ? "middle" : isLate ? "end" : undefined}>
              {words}
            </text>
          </g>
        );
      })}
    </>
  );
}

const toPoint = ({ x, y }: Spot): Point => [x, y];

/** One map: the kinds in their colors, and all other foes faint. */
function OneMap({ map, question, others, children }: { map: MapOf; question: Question; others: { at: Point; words: string }[]; children?: ReactNode }) {
  const outline = useOutline(map.id, map.hasGround);
  const [picked, pick] = useState<Picked | null>(null);
  const kinds = useMemo(() => question.sought.kinds.map((it) => ({ ...it, spots: it.spots.filter((spot) => spot.map === map.id) })).filter((it) => it.spots.length > 0), [question.sought, map]);
  useEffect(() => pick(null), [kinds]);
  const ground = useMemo(() => outline && <path className="ground" d={outline.path} />, [outline]);
  const crowds = useMemo<Crowd[]>(
    () => [
      { at: others.map((it) => it.at), kind: "other" },
      ...kinds.filter((it) => it.color !== ACCENT).map((it) => ({ at: it.spots.map(toPoint), color: it.color, boss: it.isNamed })),
    ],
    [kinds, others],
  );
  if (!outline) return <div className="board">{!map.hasGround && <p className="empty">The ground of this map is not known.</p>}{children}</div>;
  const isPerson = (it: Kind) => it.color === ACCENT;
  const named = kinds.filter((it) => it.isNamed).flatMap((it) => it.spots.map((spot) => ({ at: toPoint(spot), words: it.name, kind: isPerson(it) ? ("person" as const) : ("boss" as const) })));
  const people = question.people.flatMap((it) => it.spots.filter((spot) => spot.map === map.id).map((spot) => ({ at: toPoint(spot), words: it.words, kind: "person" as const })));
  const press = (_x: number, _y: number, away: (at: Point) => number) => {
    const all = [...kinds.flatMap((it) => it.spots.map((spot) => ({ at: toPoint(spot), words: [it.name, spot.words].filter(Boolean).join(", ") }))), ...others];
    const [best] = all.map((it) => ({ it, away: away(it.at) })).sort((a, b) => a.away - b.away);
    pick(best && best.away <= NEAR ? best.it : null);
  };
  return (
    <Board label={`${question.ask} ${question.name} on ${map.name}`} area={outline} ground={ground} land={{ map: map.id, within: [outline.path] }} crowds={crowds} press={press} marks={(place) => <Marks place={place} all={[...people, ...named.filter((it) => it.words !== picked?.words), ...(picked ? [{ ...picked, kind: "picked" as const }] : [])]} />}>
      {children}
    </Board>
  );
}

function Colored({ kind, at }: { kind: Kind; at: Point[] }) {
  return (
    <g style={{ "--dot": kind.color }}>
      <Dots at={at} kind="colored" />
    </g>
  );
}

/** A whole continent: the maps with it are bright, and a click opens one. */
function AllMaps({ continent, question, maps, open, children }: { continent: string; question: Question; maps: MapOf[]; open: (map: MapOf) => void; children?: ReactNode }) {
  const whole = useContinent(continent, maps);
  const { sought } = question;
  const bright = useMemo(() => new Set([...sought.on.map((it) => it.map.id), ...sought.named.map((it) => it.id)]), [sought]);
  const drawn = useMemo(() => {
    if (!whole) return null;
    const lying = [...whole.lying.values()];
    const order = [...bright];
    const own = lying.filter((it) => bright.has(it.map.id)).sort((a, b) => order.indexOf(a.map.id) - order.indexOf(b.map.id));
    return {
      own,
      // Closer than the whole continent, with something around the maps with it
      area: around(own.map(areaOf)) ?? whole.area,
      ground: (
        <>
          {lying.filter((it) => !bright.has(it.map.id)).map((it) => (
            <LyingGround key={it.map.id} of={it} kind="is-far" />
          ))}
          {own.map((it) => (
            <LyingGround key={it.map.id} of={it} />
          ))}
          {sought.kinds.map((kind) => (
            <Colored key={kind.key} kind={kind} at={kind.spots.flatMap((spot) => { const at = whole.lying.get(spot.map); return at ? [inContinent(at, toPoint(spot))] : []; })} />
          ))}
        </>
      ),
    };
  }, [whole, bright, sought]);
  if (!whole || !drawn) return <div className="board">{children}</div>;
  const press = (x: number, y: number) => {
    const hit = drawn.own.filter((it) => {
      const { west, south, east, north } = areaOf(it);
      return x >= west && x <= east && y >= south && y <= north;
    });
    const middle = (it: (typeof hit)[number]) => { const { west, south, east, north } = areaOf(it); return Math.hypot((west + east) / 2 - x, (south + north) / 2 - y); };
    const [best] = hit.sort((a, b) => middle(a) - middle(b));
    if (best) open(best.map);
  };
  return (
    <Board
      label={`${question.ask} ${question.name} in ${nameOfContinent(continent)}`}
      area={drawn.area}
      ground={drawn.ground}
      press={press}
      marks={(place) => (
        <Marks
          place={place}
          all={apart(place, drawn.own.map((it) => { const { west, east, south } = areaOf(it); return { at: [(west + east) / 2, south] as Point, words: it.map.name }; })).map((it) => ({ ...it, kind: "map" as const }))}
        />
      )}
    >
      {children}
    </Board>
  );
}

type Tab = "map" | "who" | "maps";

export function PlacesPage({ files, asked, slug }: { files: PlaceFiles; asked: Asked; slug: string }) {
  const address = useAddress();
  const now = useNow();
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("map");
  const { maps } = files.maps;
  const { mode } = now;
  const [begun, setBegun] = useState<string | null>(null);
  const key = address.get("map") ?? begun;
  const map = maps.find((it) => it.slug === key) ?? null;
  const question = useQuestion(files, asked, slug, map);
  const { sought } = question ?? { sought: null };
  useEffect(() => {
    if (question) document.title = `${question.ask} ${question.name} - Rust4GW`;
  }, [question?.name]);
  // The first map does not stand in the address, so that others who open the link begin with their own
  if (sought && question && key === null) {
    const first = firstShown(sought, null, now.map, question.prefersAll);
    if (first !== null) setBegun(first);
  }
  const others = useMemo(() => {
    if (!map || !sought || asked === "pet" || asked === "npc") return [];
    const own = new Set(sought.kinds.map((it) => (asked === "foe" ? slug : it.foe)));
    return files.foes.foes.flatMap((foe) => (own.has(foe.slug) ? [] : spotsIn(foe, mode).filter(([id]) => id === map.id).map(([, , level, x, y]) => ({ at: [x, y] as const, words: `${foe.name}, level ${level}` }))));
  }, [map, sought, mode]);

  const bar = (
    <Bar
      at="map-viewer"
      choose={(map, mode) => address.set({ map: map?.slug ?? null, mode })}
    />
  );
  if (!question || !sought) {
    return (
      <>
        {bar}
        <main className="starting">
          <p>There is nothing with this name.</p>
          <p>
            <a href={linkTo("map-viewer", null)}>Open the map viewer</a>
          </p>
        </main>
      </>
    );
  }

  const open = (map: MapOf) => {
    address.set({ map: map.slug });
    setNow({ map: map.slug });
    setTab("map");
  };
  const continents = CONTINENTS.filter(([it]) => [...sought.on.map(({ map }) => map), ...sought.named].some(({ continent }) => continent === it));
  const continent = map ? map.continent : (CONTINENTS.find(([it]) => it === key)?.[0] ?? continents[0]?.[0] ?? null);
  const total = sought.on.reduce((sum, it) => sum + it.count, 0);
  const here = map ? (sought.on.find((it) => it.map === map)?.count ?? 0) : total;
  const kinds = sought.kinds
    .map((kind) => ({ kind, count: map ? kind.spots.filter((it) => it.map === map.id).length : kind.spots.length }))
    .filter((it) => it.count > 0)
    .sort((a, b) => Number(a.kind.isNamed ?? false) - Number(b.kind.isNamed ?? false) || b.count - a.count);
  const counted = map
    ? question.unit === "foe"
      ? `${amount(here)} of ${count(here + others.length, "foe")}`
      : here > 0
        ? count(here, question.unit)
        : "not recorded here"
    : total > 0
      ? `${amount(total)} on ${count(sought.on.length, "map")}`
      : "not recorded yet";
  const everything = linkTo("map-viewer", null, { map: map?.slug ?? continent });
  const top = sought.on[0]?.count ?? 1;

  const list = (
    <>
      <div className="head">
        <h2>Maps with it</h2>
        <small>{sought.on.length > 0 ? `${sought.on.length} recorded` : "by the wiki"}</small>
      </div>
      <ul className="maps">
        {sought.on.map((it) => (
          <li key={it.map.id}>
            <button type="button" aria-pressed={it.map === map} onClick={() => open(it.map)}>
              <span>{nameOfMap(it.map)}</span>
              <i>{amount(it.count)}</i>
              <span className="bar" style={{ "--part": `${(it.count / top) * 100}%` }} />
            </button>
          </li>
        ))}
        {sought.named.length > 0 && sought.on.length > 0 && <li className="quiet">Only named by the wiki</li>}
        {sought.named.map((it) => (
          <li key={it.id}>
            <button type="button" aria-pressed={it === map} onClick={() => open(it)}>
              <span>{nameOfMap(it)}</span>
            </button>
          </li>
        ))}
      </ul>
      <footer>
        <span>
          {sought.others.length > 0 ? `The wiki also names ${some(sought.others, 4)}. ` : ""}
          {map ? <a href={everything}>{`Everything on ${map.name}`}</a> : "Click a map to open it."}
        </span>
      </footer>
    </>
  );
  const legend = (
    <ul className="kinds">
      {kinds.map(({ kind, count }) => (
        <li key={kind.key} style={{ "--dot": kind.color }}>
          {kind.foe ? <a href={linkTo("foes", kind.foe)}>{kind.name}</a> : <span>{kind.name}</span>}
          <i>{amount(count)}</i>
        </li>
      ))}
      {others.length > 0 && (
        <li className="quiet" style={{ "--dot": "#8a7fa1" }}>
          <span>{asked === "drops" ? "Foes that don't drop it" : "Other foes"}</span>
          <i>{amount(others.length)}</i>
        </li>
      )}
    </ul>
  );
  const card = (
    <>
      <div className="card">
        {question.tile}
        <div>
          <b>{question.name}</b>
          <small>{question.about}</small>
        </div>
      </div>
      {question.card}
    </>
  );
  const buttons = (
    <div className="card-buttons">
      <a className="button is-main" href={question.page}>{`All about ${question.name}`}</a>
      {asked === "drops" && map && here > 0 && (
        <a className="button" href={linkTo("route-planner", null, { map: map.slug, mode })}>
          Plan a farm here
        </a>
      )}
    </div>
  );
  const chip = (
    <span className="chip">
      {question.tile}
      <span>
        {question.ask} <b>{question.name}</b>
      </span>
      <a href={everything} aria-label={map ? `Show everything on ${map.name}` : "Show everything"} title={map ? `Show everything on ${map.name}` : "Show everything"}>
        <Icon of="close" />
      </a>
    </span>
  );
  const board = map ? (
    <OneMap map={map} question={question} others={others} />
  ) : continent ? (
    <AllMaps continent={continent} question={question} maps={maps} open={open}>
      {continents.length > 1 && (
        <div className="toggles board-top">
          {continents.map(([it, name]) => (
            <button key={it} type="button" aria-pressed={it === continent} onClick={() => address.set({ map: it })}>
              {name}
            </button>
          ))}
        </div>
      )}
    </AllMaps>
  ) : (
    <p className="empty">{sought.others.length > 0 ? `Nobody has recorded it, and there is no map here for what the wiki names: ${listed(sought.others)}.` : `Nobody knows where ${question.name} is.`}</p>
  );

  if (isNarrow) {
    return (
      <>
        {bar}
        <main className="places is-narrow">
          {tab === "map" ? (
            <>
              <div className="map-part">
                {board}
                {chip}
              </div>
              <section className="below">
                <div>
                  <b>{map ? (here > 0 ? `${count(here, question.unit)} here` : "Not recorded here") : counted}</b>
                  <a href={question.page}>All about it</a>
                </div>
                {asked === "drops" && legend}
                <div className="map-chips">
                  {map?.continent && (
                    <button type="button" onClick={() => address.set({ map: map.continent })}>
                      All maps
                    </button>
                  )}
                  {sought.on.map((it) => (
                    <button key={it.map.id} type="button" aria-pressed={it.map === map} onClick={() => open(it.map)}>
                      {it.map.name}
                      <b>{amount(it.count)}</b>
                    </button>
                  ))}
                </div>
              </section>
            </>
          ) : tab === "who" ? (
            <section className="pane scrolls">
              {legend}
              {card}
              {buttons}
            </section>
          ) : (
            <section className="pane scrolls">{list}</section>
          )}
          <Tabs tabs={[["map", "Map"], ["who", asked === "drops" ? "Who" : "About it"], ["maps", "Maps"]]} at={tab} show={setTab} />
        </main>
      </>
    );
  }
  return (
    <>
      {bar}
      <main className="places">
        <div className="top">
          <h1>{map ? nameOfMap(map) : continent ? nameOfContinent(continent) : "Map viewer"}</h1>
          {chip}
          <span className="quiet" role="status">{counted}</span>
          <div className="toggles">
            <button type="button" aria-pressed={map !== null} disabled={!map && sought.on.length + sought.named.length === 0} onClick={() => map ?? open((sought.on.find((it) => it.map.slug === now.map) ?? sought.on[0])?.map ?? sought.named[0]!)}>
              This map
            </button>
            <button type="button" aria-pressed={map === null} disabled={!continent} onClick={() => continent && address.set({ map: continent })}>
              All maps
            </button>
            {map && (
              <a className="button" href={linkTo("map-viewer", null, { map: map.slug, view: "3d" })}>
                3D
              </a>
            )}
          </div>
        </div>
        <section className="pane" aria-label="Maps with it">
          {list}
        </section>
        <section className="pane" aria-label="Map">
          {board}
        </section>
        <section className="pane about" aria-label={question.name}>
          {(asked === "drops" || kinds.length > 1) && (
            <>
              <div className="head">
                <h2>{asked === "drops" ? (map ? "Who drops it here" : "Who drops it") : "On the map"}</h2>
                <small>{here > 0 ? count(here, question.unit) : "nobody recorded"}</small>
              </div>
              {legend}
            </>
          )}
          <div className="scrolls">{card}</div>
          {buttons}
        </section>
      </main>
    </>
  );
}
