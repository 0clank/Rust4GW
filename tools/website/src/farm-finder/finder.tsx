import { useMemo, useState } from "react";
import { hasPicture, Picture } from "../community/legs";
import { timeOf } from "../community/list";
import { placesFrom, type PlaceOf } from "../community/places";
import { walkFrom, type Trip, type Trips } from "../community/routes";
import type { Mode } from "../build-editor/team";
import { Choice, Part } from "../database/frame";
import { Line, useOutline } from "../database/details";
import { spotsIn } from "../database/model";
import { useAddress } from "../site/address";
import { Bar } from "../site/bar";
import { SmallMap, type Crowd, type Point } from "../site/board";
import { RARITIES, slugOf, type Files, type FoeOf } from "../site/data";
import type { Glyph } from "../site/glyphs";
import { linkTo, setNow } from "../site/now";
import { ItemTile, Sign, Tabs, useNarrow } from "../site/ui";
import { amount, count } from "../site/words";
import { AFTER, droppersOf, farmsOf, itemsOf, itemsOn, mapRows, preyOf, ranked, SORTS, tripRows, type After, type Recorded, type Row, type Sort } from "./farms";

type FarmFiles = Pick<Files, "maps" | "foes" | "items" | "runs">;

const WORDS: Record<After, { name: string; column: string; unit: string }> = {
  gold: { name: "Gold items", column: "Gold items an hour", unit: "an hour" },
  coins: { name: "Coins", column: "Coins an hour", unit: "an hour" },
  foes: { name: "Many foes", column: "Foes an hour", unit: "an hour" },
  item: { name: "One item", column: "Foes with it an hour", unit: "foes an hour" },
};
const COLUMNS: After[] = ["gold", "coins", "foes"];
const FROM: Record<Sort, { name: string; sign: Glyph }> = {
  map: { name: "Whole maps", sign: "map" },
  ours: { name: "Our farms", sign: "swords" },
  shared: { name: "Of players", sign: "route" },
};
const TIMES = ["20", "30", "45", "60"];
/** Items under "What can drop there". */
const SHOWN = 6;

const minutes = (seconds: number) => `${Math.max(1, Math.round(seconds / 60))} min`;
/** Gold items are few, so they need a digit more. What nobody has recorded is only about right. */
const said = (after: After, row: Row) => {
  const value = row[after];
  return value === null ? "" : `${row.recorded ? "" : "about "}${after === "gold" ? value.toFixed(1) : amount(Math.round(value))}`;
};
/** The average of several runs is seldom a whole number. */
const some = (value: number) => (Number.isInteger(value) || value >= 10 ? amount(Math.round(value)) : value.toFixed(1));

type Tab = "farms" | "filter" | "chosen";

/** `asked` is null if our farms and those of players could not be loaded. */
export function FarmFinder({ files, asked }: { files: FarmFiles; asked: Trips | null }) {
  const address = useAddress("farm-finder");
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("farms");
  /** The name of an item, as long as there is none with it. */
  const [written, setWritten] = useState<string | null>(null);
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const farms = useMemo(() => farmsOf(files.runs.runs, maps), []);
  const { trips, unseen } = asked ?? { trips: [], unseen: {} };
  const placeOf = useMemo(() => placesFrom(files.maps.maps, unseen), [asked]);

  // The pages of the items only say which item
  const after = AFTER.find((it) => it === address.get("for")) ?? (address.has("item") ? "item" : "gold");
  const item = after === "item" ? (files.items.items.find((it) => it.slug === address.get("item")) ?? null) : null;
  const droppers = useMemo(() => (item ? droppersOf(item, files.foes) : null), [item]);
  const all = useMemo(() => (after === "item" && !item ? [] : ranked([...mapRows(farms, maps, droppers), ...tripRows(trips, files, item)], after)), [after, item, asked]);

  const [time, party, region] = ["time", "party", "region"].map((it) => address.get(it)) as [string | null, string | null, string | null];
  const regionsOf = (row: Row) => row.maps.flatMap((it) => placeOf(it).region ?? []);
  const fitting = all.filter(
    (it) =>
      (!time || (it.seconds !== null && it.seconds <= Number(time) * 60)) &&
      // Our farms without a number go with any party, and a map without one was never recorded
      (!party || (it.party === null ? it.trip !== null : it.party <= Number(party))) &&
      (!region || regionsOf(it).some((name) => slugOf(name) === region)),
  );
  const from = SORTS.find((it) => it === address.get("from")) ?? null;
  const rows = fitting.filter((it) => !from || it.sort === from);
  const regions = [...new Set(all.flatMap(regionsOf))].sort((a, b) => a.localeCompare(b));
  const parties = [...new Set([...farms, ...trips].flatMap((it) => it.party ?? []))].sort((a, b) => a - b);
  const chosen = rows.find((it) => it.key === address.get("farm")) ?? rows[0] ?? null;
  const choose = ({ key, maps: on, mode }: Row) => {
    address.set({ farm: key });
    const map = on.map((it) => maps.get(it)).find((it) => it !== undefined);
    if (map) setNow({ map: map.slug, ...(mode ? { mode } : {}) });
    setTab("chosen");
  };
  /** "by Bea, Wajjun Bazaar". The name of a whole map says it already. */
  const aboutOf = ({ trip, maps: on, mode }: Row) => {
    if (!trip) return regionsOf({ maps: on } as Row).join("");
    const [first, ...others] = on.map((it) => placeOf(it).name);
    return [...(trip.by === null ? [] : [`by ${trip.by}`]), others.length > 1 ? `${first} and ${others.length} more` : [first, ...others].join(", "), ...(mode === "normal" ? ["normal mode"] : [])].join(", ");
  };

  const wants = (
    <div className="wants toggles" role="group" aria-label="What are you after?">
      {AFTER.map((it) => (
        <button key={it} type="button" aria-pressed={it === after} onClick={() => address.set({ for: it === "gold" ? null : it, item: null })}>
          {WORDS[it].name}
        </button>
      ))}
    </div>
  );
  const sorts = (
    <div className="sorts toggles" role="group" aria-label="Which farms?">
      {[null, ...SORTS].map((it) => (
        <button key={it ?? "all"} type="button" aria-pressed={it === from} onClick={() => address.set({ from: it })}>
          {it ? FROM[it].name : "All"} <small>{fitting.filter((row) => !it || row.sort === it).length}</small>
        </button>
      ))}
    </div>
  );
  const missing = asked === null && <span className="quiet">Our farms and those of players could not be loaded.</span>;
  const pick = after === "item" && (
    <label className="search-field">
      <Sign of="search" size={16} />
      <input
        type="search"
        list="items"
        aria-label="Which item?"
        placeholder="Which item?"
        value={written ?? item?.name ?? ""}
        onInput={(event) => {
          const name = event.currentTarget.value.toLowerCase();
          const found = files.items.items.find((it) => it.foes > 0 && it.name.toLowerCase() === name);
          setWritten(found || name === "" ? null : event.currentTarget.value);
          if (found || name === "") address.set({ item: found?.slug ?? null });
        }}
      />
      <datalist id="items">
        {files.items.items.filter((it) => it.foes > 0).map((it) => (
          <option key={it.slug} value={it.name} />
        ))}
      </datalist>
    </label>
  );
  const times = (
    <Choice label="Time" options={[{ value: null, name: "Any time" }, ...TIMES.map((it) => ({ value: it, name: `Up to ${it} min` }))]} value={time} choose={(it) => address.set({ time: it })} />
  );
  const sizes = (
    <Choice label="Party" options={[{ value: null, name: "Any party" }, ...parties.map((it) => ({ value: String(it), name: it === 1 ? "Alone" : it === parties.at(-1) ? `Up to ${it} people` : `For ${it} people or fewer` }))]} value={party} choose={(it) => address.set({ party: it })} />
  );
  const places = (
    <Choice label="Region" options={[{ value: null, name: "All regions" }, ...regions.map((it) => ({ value: slugOf(it), name: it }))]} value={region} choose={(it) => address.set({ region: it })} />
  );
  const once = rows.filter((it) => it.recorded?.runs === 1).length;
  const isReckoned = rows.some((it) => !it.recorded && it.foes !== null);
  const note = item
    ? "How often a foe drops it is not known, so this counts the foes that can."
    : `Counted in recorded runs in hard mode.${once > 0 && once >= farms.length / 2 ? " Most were recorded once, so this can still change." : ""}${isReckoned ? ' "About" is worked out from the foes on the way.' : ""}`;
  const none = (
    <p className="empty">
      {after === "item" && !item ? "Choose an item, and here is where the most foes drop it." : item && all.length === 0 ? `Nobody who drops ${item.name} was recorded in hard mode.` : from === "shared" && fitting.every((it) => it.sort !== "shared") ? 'Nobody has shared one like that yet. "Share it" in the route planner puts yours in here.' : "No farm is like that."}
    </p>
  );
  const most = (column: After) => Math.max(...rows.map((it) => it[column] ?? 0), Number.MIN_VALUE);
  const bar = <Bar at="farm-finder" choose={(map) => address.set({ farm: map?.slug ?? null })} />;
  const empty = <p className="empty">Choose a farm in the list.</p>;

  if (isNarrow) {
    return (
      <>
        {bar}
        <main className="farms is-narrow">
          {tab === "farms" ? (
            <section className="pane scrolls">
              <div className="asks">
                <p className="quiet">What are you after?</p>
                {wants}
                {pick}
                {sorts}
                {missing}
              </div>
              {rows.length === 0 && none}
              <ol className="farm-list">
                {rows.map((it, at) => (
                  <li key={it.key}>
                    <button type="button" onClick={() => choose(it)}>
                      <small>{at + 1}</small>
                      <span>{it.name}</span>
                      {it[after] === null && it.droppers === null ? <small>not known yet</small> : <b className={`of-${after}`}>{it[after] === null ? count(it.droppers ?? 0, "foe") : `${said(after, it)} ${WORDS[after].unit}`}</b>}
                      {it.trip ? <small className="where">{aboutOf(it)}</small> : <span className={`bar of-${after}`} style={{ "--part": `${((it[after] ?? 0) / most(after)) * 100}%` }} />}
                      <small>{[...(it.seconds === null ? [] : [it.trip ? timeOf(it.seconds) : minutes(it.seconds)]), it.recorded ? count(it.recorded.runs, "run") : "no run yet"].join(", ")}</small>
                    </button>
                  </li>
                ))}
              </ol>
            </section>
          ) : tab === "filter" ? (
            <section className="pane scrolls filters">
              <Part name="How long one run takes">{times}</Part>
              <Part name="How many go there">{sizes}</Part>
              <Part name="Where">{places}</Part>
              <button type="button" className="act" onClick={() => setTab("farms")}>{`Show ${count(rows.length, "farm")}`}</button>
            </section>
          ) : (
            <section className="pane scrolls">{chosen ? <Chosen key={chosen.key} row={chosen} files={files} item={item?.name ?? null} placeOf={placeOf} about={aboutOf(chosen)} /> : empty}</section>
          )}
          {tab === "farms" && <p className="note">{note}</p>}
          <Tabs tabs={[["farms", "Farms"], ["filter", "Filter"], ["chosen", "Chosen farm"]]} at={tab} show={setTab} />
        </main>
      </>
    );
  }
  const columns = after === "item" ? (["item", ...COLUMNS] as const) : COLUMNS;
  return (
    <>
      {bar}
      <main className="farms">
        <div className="top">
          <h1>What are you after?</h1>
          {wants}
          {pick}
          <div className="choices">
            {times}
            {sizes}
            {places}
          </div>
        </div>
        <section className="pane list" aria-label="Farms">
          <header className="from">
            {sorts}
            {missing}
          </header>
          <div className="rows">
            {rows.length === 0 ? (
              none
            ) : (
              <table>
                <thead>
                  <tr>
                    <th />
                    <th>Farm</th>
                    {columns.map((it) => (
                      <th key={it} className="number" aria-sort={it === after ? "descending" : undefined}>
                        <button type="button" className="bare" onClick={() => it !== "item" && after !== "item" && address.set({ for: it === "gold" ? null : it })}>
                          {WORDS[it].column}
                        </button>
                      </th>
                    ))}
                    <th className="number">One run</th>
                    <th className="number">Recorded runs</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((it, at) => (
                    <tr key={it.key} className={it === chosen ? "is-chosen" : undefined} onClick={() => choose(it)}>
                      <td className="quiet number">{at + 1}</td>
                      <td>
                        <button type="button" className="bare">
                          <Sign of={FROM[it.sort].sign} size={16} />
                          {it.name}
                          <span className="quiet" title={aboutOf(it)}>
                            {aboutOf(it)}
                          </span>
                        </button>
                      </td>
                      {columns.map((column) => (
                        <td key={column} className={column === after ? "number is-sorted" : "number"}>
                          {it[column] !== null ? said(column, it) : column === "item" && it.droppers !== null ? `${it.droppers} in one run` : column === after && <span className="quiet">not known yet</span>}
                          <span className={`bar of-${column}`} style={{ "--part": `${((it[column] ?? 0) / most(column)) * 100}%` }} hidden={it[column] === null && column !== after} />
                        </td>
                      ))}
                      <td className="number">{it.seconds !== null && (it.trip ? timeOf(it.seconds) : minutes(it.seconds))}</td>
                      <td className={it.recorded && it.recorded.runs > 1 ? "number" : "number is-few"}>{it.recorded?.runs ?? 0}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
          <footer>{note}</footer>
        </section>
        <section className="pane chosen" aria-label="Chosen farm">
          {chosen ? <Chosen key={chosen.key} row={chosen} files={files} item={item?.name ?? null} placeOf={placeOf} about={aboutOf(chosen)} /> : empty}
        </section>
      </main>
    </>
  );
}

const toPoint = ([, , , x, y]: readonly [unknown, unknown, unknown, number, number]): Point => [x, y];

type OfChosen = { row: Row; files: FarmFiles; item: string | null; placeOf: PlaceOf; about: string };

const Chosen = (props: OfChosen) => (props.row.trip ? <ChosenTrip {...props} trip={props.row.trip} /> : <ChosenMap {...props} />);

function Figures({ row: { trip, seconds, killed, recorded, gold } }: { row: Row }) {
  return (
    <ul className="figures">
      <li>
        <b>{seconds === null ? "?" : trip ? timeOf(seconds) : minutes(seconds)}</b>
        one run
      </li>
      <li>
        <b>{killed === null ? "?" : `${recorded ? "" : "about "}${some(killed)}`}</b>
        {recorded ? "foes killed" : "foes on the way"}
      </li>
      <li>
        <b>{recorded ? some(recorded.items.gold) : gold === null || seconds === null ? "?" : `about ${((gold * seconds) / 3_600).toFixed(1)}`}</b>
        gold items
      </li>
    </ul>
  );
}

function Dropped({ recorded: { runs, items, coins } }: { recorded: Recorded }) {
  const total = RARITIES.reduce((sum, it) => sum + items[it], 0);
  return (
    <>
      <div className="dropped">
        <h3>{runs === 1 ? "What dropped" : "What dropped in a run"}</h3>
        {total > 0 && (
          <div className="shares">
            {RARITIES.map((it) => items[it] > 0 && <i key={it} className={`is-${it}`} style={{ flexGrow: items[it] }} />)}
          </div>
        )}
        <p className="quiet">{`${RARITIES.flatMap((it) => (items[it] > 0 ? [`${some(items[it])} ${it}`] : [])).join(", ") || "No items"}. ${count(Math.round(coins), "coin")}.`}</p>
      </div>
      {runs === 1 && (
        <p className="warns">
          <Sign of="warning" size={18} />
          Only one recorded run, so this can be luck. Two more runs would tell.
        </p>
      )}
    </>
  );
}

/** With how many foes have each one, if that is known. */
function Drops({ of, files, map }: { of: [name: string, foes: number][]; files: FarmFiles; map: { slug: string; mode: Mode } | null }) {
  return (
    of.length > 0 && (
      <>
        <h3>What can drop there</h3>
        <ul className="links">
          {of.slice(0, SHOWN).map(([name, foes]) => {
            const known = files.items.items.find((it) => it.name === name);
            return <Line key={name} href={known && (map ? linkTo("map-viewer", null, { drops: known.slug, ...map, map: map.slug }) : linkTo("items", known.slug))} picture={<ItemTile name={name} kind={known?.kind} />} name={name} about={foes > 0 ? `from ${count(foes, "foe")}` : ""} />;
          })}
        </ul>
      </>
    )
  );
}

function ChosenTrip({ row, trip, files, item, placeOf, about }: OfChosen & { trip: Trip }) {
  const prey = useMemo(() => preyOf(trip, files.foes), [trip]);
  const met = prey?.met ?? [];
  // The way there from the outpost says less than the map on which it happens
  const main = trip.legs.toSorted((a, b) => met.filter((it) => it.spot[0] === b.map).length - met.filter((it) => it.spot[0] === a.map).length || pointsOf(b) - pointsOf(a))[0];
  const place = main && placeOf(main.map);
  const drops = useMemo(() => (prey ? itemsOf(prey) : []), [prey]);
  const isWith = (foe: FoeOf) => item === null || foe.drops.some(([name]) => name === item);
  const crowds = useMemo<Crowd[]>(() => {
    const at = (is: boolean) => met.filter((it) => it.spot[0] === main?.map && isWith(it.foe) === is).map((it) => toPoint(it.spot));
    return [{ at: at(false), kind: "other" }, { at: at(true) }];
  }, [met, main, item]);
  const steps = useMemo(() => (main ? [main] : []), [main]);
  const map = files.maps.maps.find((it) => it.id === main?.map);
  // A shared way does not say where one comes in from its outpost
  const entrance = main === trip.legs[0] ? map?.from?.find((it) => it.outpost === trip.from) : undefined;
  const walk = main && entrance ? walkFrom(entrance.back, [main]) : main?.walk;
  return (
    <>
      <div className="head">
        <h2>{row.name}</h2>
        <small>{trip.by === null ? "our farm" : `by ${trip.by}`}</small>
      </div>
      <p className="where quiet">{[...(trip.by === null ? [about] : [about.replace(`by ${trip.by}, `, "")]), ...(row.mode === "hard" ? ["hard mode"] : []), row.party === null ? "any party" : row.party === 1 ? "alone" : `a party of ${row.party}`].join(", ")}</p>
      {main && place && hasPicture({ ...main, town: false, steps: [main] }, place) && (
        <Picture map={main.map} hasGround={place.hasGround} steps={steps} walk={walk} label={`The way on ${place.name}`} crowds={crowds} />
      )}
      <Figures row={row} />
      {trip.about && <p className="trip-about">{trip.about.split("\n\n")[0]}</p>}
      {row.recorded ? (
        <Dropped recorded={row.recorded} />
      ) : (
        <p className="empty">
          Nobody has recorded this farm yet
          {row.foes === null
            ? ", so its loot is not known."
            : `. The foes are those that were recorded where it goes${row.gold === null ? "" : ", and the gold items are your part of what so many drop in recorded runs"}.`}
          {trip.by !== null && " Its time is that of walking and waiting."}
        </p>
      )}
      <Drops of={drops} files={files} map={map && met.length > 0 ? { slug: map.slug, mode: met.some((it) => it.spot[1] === 1) ? "hard" : "normal" } : null} />
      {row.others.length > 0 && (
        <>
          <h3>Other ways to do it</h3>
          <ul className="links">
            {row.others.map((it) => (
              <Line key={it.id} href={linkTo("routes", it.id)} name={it.name} about={it.seconds === null ? "" : `${timeOf(it.seconds)} for a run`} />
            ))}
          </ul>
        </>
      )}
      <div className="card-buttons">
        <a className="button is-main" href={linkTo("routes", trip.id)}>
          {trip.by === null ? "See its route and its team" : "See its route"}
        </a>
        {map && (
          <a className="button" href={linkTo("map-viewer", null, { map: map.slug, ...(row.mode ? { mode: row.mode } : {}) })}>
            Map viewer
          </a>
        )}
        <a className="button" href={linkTo("routes", null)}>
          All routes
        </a>
      </div>
    </>
  );
}

const pointsOf = (leg: Trip["legs"][number]) => leg.parts.reduce((sum, it) => sum + it.points.length, 0);

function ChosenMap({ row, files, item }: OfChosen) {
  const map = files.maps.maps.find((it) => it.id === row.maps[0])!;
  const outline = useOutline(map.id, map.hasGround);
  const { with: droppers, others } = useMemo(() => {
    const found: { with: Point[]; others: Point[] } = { with: [], others: [] };
    for (const foe of files.foes.foes) {
      const own = item === null || foe.drops.some(([name]) => name === item) ? found.with : found.others;
      for (const spot of spotsIn(foe, "hard")) if (spot[0] === map.id) own.push(toPoint(spot));
    }
    return found;
  }, [map, item]);
  const crowds = useMemo<Crowd[]>(() => [{ at: others, kind: "other" }, { at: droppers }], [others, droppers]);
  const drops = useMemo(() => itemsOn(map.id, files.foes), [map]);
  const link = (tool: Parameters<typeof linkTo>[0]) => linkTo(tool, null, { map: map.slug, mode: "hard" });
  return (
    <>
      <div className="head">
        <h2>{row.name}</h2>
        <small>vanquish, hard mode</small>
      </div>
      <div className="still">
        {outline && (
          <SmallMap map={map.id} ground={outline} crowds={crowds} label={`${map.name} with its foes`} />
        )}
      </div>
      {row.recorded ? (
        <>
          <Figures row={row} />
          <Dropped recorded={row.recorded} />
        </>
      ) : (
        <p className="empty">Nobody has recorded a whole run here yet, so its time and loot are not known.</p>
      )}
      <Drops of={drops} files={files} map={{ slug: map.slug, mode: "hard" }} />
      <div className="card-buttons">
        <a className="button is-main" href={link("team-finder")}>
          Find the fastest team
        </a>
        <a className="button" href={linkTo("vanquish-guide", map.slug)}>
          Vanquish guide
        </a>
        <a className="button" href={link("map-viewer")}>
          Map viewer
        </a>
      </div>
    </>
  );
}
