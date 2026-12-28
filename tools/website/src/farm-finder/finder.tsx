import { useMemo, useState } from "react";
import { Choice, Part } from "../database/frame";
import { Line, useOutline } from "../database/details";
import { spotsIn } from "../database/model";
import { useAddress } from "../site/address";
import { Bar } from "../site/bar";
import { Dots, StillMap, type Point } from "../site/board";
import { RARITIES, slugOf, type Files, type MapOf } from "../site/data";
import { linkTo, nameOfMap, setNow } from "../site/now";
import { ItemTile, Sign, Tabs, useNarrow } from "../site/ui";
import { amount, count } from "../site/words";
import { AFTER, droppersOf, farmsOf, itemsOn, rowsOf, type After, type Row } from "./farms";

type FarmFiles = Pick<Files, "maps" | "foes" | "items" | "runs">;

const WORDS: Record<After, { name: string; column: string; unit: string }> = {
  gold: { name: "Gold items", column: "Gold items an hour", unit: "an hour" },
  coins: { name: "Coins", column: "Coins an hour", unit: "an hour" },
  foes: { name: "Many foes", column: "Foes an hour", unit: "an hour" },
  item: { name: "One item", column: "Foes with it an hour", unit: "foes an hour" },
};
const COLUMNS: After[] = ["gold", "coins", "foes"];
const TIMES = ["20", "30", "45", "60"];
/** Items under "What can drop there". */
const SHOWN = 6;

const minutes = (seconds: number) => `${Math.max(1, Math.round(seconds / 60))} min`;
/** Gold items are few, so they need a digit more. */
const said = (after: After, value: number | null) => (value === null ? "" : after === "gold" ? value.toFixed(1) : amount(Math.round(value)));
/** The average of several runs is seldom a whole number. */
const some = (value: number) => (Number.isInteger(value) || value >= 10 ? amount(Math.round(value)) : value.toFixed(1));

type Tab = "farms" | "filter" | "chosen";

export function FarmFinder({ files }: { files: FarmFiles }) {
  const address = useAddress("farm-finder");
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("farms");
  /** The name of an item, as long as there is none with it. */
  const [written, setWritten] = useState<string | null>(null);
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const farms = useMemo(() => farmsOf(files.runs.runs, maps), []);

  const after = AFTER.find((it) => it === address.get("for")) ?? "gold";
  const item = after === "item" ? (files.items.items.find((it) => it.slug === address.get("item")) ?? null) : null;
  const droppers = useMemo(() => (item ? droppersOf(item, files.foes) : null), [item]);
  const all = useMemo(() => (after === "item" && !droppers ? [] : rowsOf(farms, maps, after, droppers)), [after, droppers]);

  const [time, party, region] = ["time", "party", "region"].map((it) => address.get(it)) as [string | null, string | null, string | null];
  const rows = all.filter(
    ({ map, farm }) =>
      (!time || (farm !== null && farm.seconds <= Number(time) * 60)) &&
      (!party || (farm !== null && farm.party <= Number(party))) &&
      (!region || (map.region !== null && slugOf(map.region) === region)),
  );
  const regions = [...new Set(farms.flatMap((it) => it.map.region ?? []))].sort((a, b) => a.localeCompare(b));
  const parties = [...new Set(farms.map((it) => it.party))].sort((a, b) => a - b);
  const chosen = rows.find((it) => it.map.slug === address.get("farm")) ?? rows[0] ?? null;
  const choose = (map: MapOf) => {
    address.set({ farm: map.slug });
    setNow({ map: map.slug, mode: "hard" });
    setTab("chosen");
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
    <Choice label="Party" options={[{ value: null, name: "Any party" }, ...parties.map((it) => ({ value: String(it), name: it === parties.at(-1) ? `Up to ${it} people` : `For ${it} people or fewer` }))]} value={party} choose={(it) => address.set({ party: it })} />
  );
  const places = (
    <Choice label="Region" options={[{ value: null, name: "All regions" }, ...regions.map((it) => ({ value: slugOf(it), name: it }))]} value={region} choose={(it) => address.set({ region: it })} />
  );
  const once = rows.filter((it) => it.farm?.runs === 1).length;
  const note = item
    ? "How often a foe drops it is not known, so this counts the foes that can."
    : `Counted in recorded runs in hard mode.${once > rows.length / 2 ? " Most maps were recorded once, so this can still change." : ""}`;
  const none = (
    <p className="empty">
      {after === "item" && !item ? "Choose an item, and here is where the most foes drop it." : item && all.length === 0 ? `Nobody who drops ${item.name} was recorded in hard mode.` : "No recorded farm is like that."}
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
              </div>
              {rows.length === 0 && none}
              <ol className="farm-list">
                {rows.map((it, at) => (
                  <li key={it.map.id}>
                    <button type="button" onClick={() => choose(it.map)}>
                      <small>{at + 1}</small>
                      <span>{nameOfMap(it.map)}</span>
                      <b className={`of-${after}`}>{it[after] === null ? count(it.droppers ?? 0, "foe") : `${said(after, it[after])} ${WORDS[after].unit}`}</b>
                      <span className={`bar of-${after}`} style={{ "--part": `${((it[after] ?? 0) / most(after)) * 100}%` }} />
                      <small>{it.farm ? `${minutes(it.farm.seconds)}, ${count(it.farm.runs, "run")}` : "no run yet"}</small>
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
            <section className="pane scrolls">{chosen ? <Chosen key={chosen.map.id} row={chosen} files={files} item={item?.name ?? null} /> : empty}</section>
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
                    <tr key={it.map.id} className={it === chosen ? "is-chosen" : undefined} onClick={() => choose(it.map)}>
                      <td className="quiet number">{at + 1}</td>
                      <td>
                        <button type="button" className="bare">
                          {nameOfMap(it.map)}
                        </button>
                      </td>
                      {columns.map((column) => (
                        <td key={column} className={column === after ? "number is-sorted" : "number"}>
                          {column === "item" && it.item === null ? `${it.droppers} in one run` : said(column, it[column])}
                          <span className={`bar of-${column}`} style={{ "--part": `${((it[column] ?? 0) / most(column)) * 100}%` }} />
                        </td>
                      ))}
                      <td className="number">{it.farm && minutes(it.farm.seconds)}</td>
                      <td className={it.farm && it.farm.runs > 1 ? "number" : "number is-few"}>{it.farm?.runs ?? 0}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
          <footer>{note}</footer>
        </section>
        <section className="pane chosen" aria-label="Chosen farm">
          {chosen ? <Chosen key={chosen.map.id} row={chosen} files={files} item={item?.name ?? null} /> : empty}
        </section>
      </main>
    </>
  );
}

const toPoint = ([, , , x, y]: readonly [unknown, unknown, unknown, number, number]): Point => [x, y];

function Chosen({ row: { map, farm }, files, item }: { row: Row; files: FarmFiles; item: string | null }) {
  const outline = useOutline(map.id, map.hasGround);
  const { with: droppers, others } = useMemo(() => {
    const found: { with: Point[]; others: Point[] } = { with: [], others: [] };
    for (const foe of files.foes.foes) {
      const own = item === null || foe.drops.some(([name]) => name === item) ? found.with : found.others;
      for (const spot of spotsIn(foe, "hard")) if (spot[0] === map.id) own.push(toPoint(spot));
    }
    return found;
  }, [map, item]);
  const drops = useMemo(() => itemsOn(map.id, files.foes).slice(0, SHOWN), [map]);
  const total = farm ? RARITIES.reduce((sum, it) => sum + farm.items[it], 0) : 0;
  const link = (tool: Parameters<typeof linkTo>[0]) => linkTo(tool, null, { map: map.slug, mode: "hard" });
  return (
    <>
      <div className="head">
        <h2>{nameOfMap(map)}</h2>
        <small>vanquish, hard mode</small>
      </div>
      <div className="still">
        {outline && (
          <StillMap ground={outline} label={`${map.name} from above, with its foes`}>
            <Dots at={others} kind="other" />
            <Dots at={droppers} />
          </StillMap>
        )}
      </div>
      {farm ? (
        <>
          <ul className="figures">
            <li>
              <b>{minutes(farm.seconds)}</b>
              one run
            </li>
            <li>
              <b>{some(farm.killed)}</b>
              foes killed
            </li>
            <li>
              <b>{some(farm.items.gold)}</b>
              gold items
            </li>
          </ul>
          <div className="dropped">
            <h3>{farm.runs === 1 ? "What dropped" : "What dropped in a run"}</h3>
            {total > 0 && (
              <div className="shares">
                {RARITIES.map((it) => farm.items[it] > 0 && <i key={it} className={`is-${it}`} style={{ flexGrow: farm.items[it] }} />)}
              </div>
            )}
            <p className="quiet">{`${RARITIES.flatMap((it) => (farm.items[it] > 0 ? [`${some(farm.items[it])} ${it}`] : [])).join(", ") || "No items"}. ${count(Math.round(farm.coins), "coin")}.`}</p>
          </div>
          {farm.runs === 1 && (
            <p className="warns">
              <Sign of="warning" size={18} />
              Only one recorded run, so this can be luck. Two more runs would tell.
            </p>
          )}
        </>
      ) : (
        <p className="empty">Nobody has recorded a whole run here yet, so its time and loot are not known.</p>
      )}
      {drops.length > 0 && (
        <>
          <h3>What can drop there</h3>
          <ul className="links">
            {drops.map(([name, foes]) => {
              const known = files.items.items.find((it) => it.name === name);
              return <Line key={name} href={known && linkTo("map-viewer", null, { drops: known.slug, map: map.slug, mode: "hard" })} picture={<ItemTile name={name} kind={known?.kind} />} name={name} about={`from ${count(foes, "foe")}`} />;
            })}
          </ul>
        </>
      )}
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
