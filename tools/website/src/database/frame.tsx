// What all lists of the database are made of: a field to write in, filters beside the list or in a sheet on a phone, and the list itself.

import { useEffect, useMemo, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { Slider } from "../site/field";
import { useAddress, type Address, type Values } from "../site/address";
import { openMaps } from "../site/bar";
import { slugOf, type Files, type MapOf } from "../site/data";
import { load } from "../site/load";
import { LoadingPart } from "../site/loading";
import { nameOfMap, setNow, useNow, type Mode } from "../site/now";
import { CAMPAIGNS } from "../site/quests";
import { Icon, Sign, useNarrow } from "../site/ui";
import { amount, capital, CLASSES, LETTERS, whyOf } from "../site/words";
import type { WantedPlace } from "./model";

/** Files of the server, once all of them are there. */
export function useFiles<K extends keyof Files>(...names: K[]): { files: Pick<Files, K> | null; failed: string } {
  const [state, setState] = useState<{ files: Pick<Files, K> | null; failed: string }>({ files: null, failed: "" });
  useEffect(() => {
    Promise.all(names.map(async (name) => [name, await load(name)] as const)).then(
      (all) => setState({ files: Object.fromEntries(all) as unknown as Pick<Files, K>, failed: "" }),
      (error: unknown) => setState({ files: null, failed: whyOf(error) }),
    );
  }, []);
  return state;
}

// Filters

export interface Chip {
  name: string;
  /** What to change in the address to take it away. */
  clear: Values | (() => void);
}

export const Part = ({ name, children }: { name: string; children: ReactNode }) => (
  <section className="part">
    <h3>{name}</h3>
    {children}
  </section>
);

export interface Option {
  /** `null` is the one without a filter. */
  value: string | null;
  name: string;
  count?: number | undefined;
}

/** One of a few, with how many there are of each. */
export function Lines({ options, value, choose }: { options: Option[]; value: string | null; choose: (value: string | null) => void }) {
  return (
    <div className="lines">
      {options.map((it) => (
        <button key={it.value} type="button" aria-pressed={it.value === value} onClick={() => choose(it.value)}>
          <span>{it.name}</span>
          {it.count !== undefined && <small>{amount(it.count)}</small>}
        </button>
      ))}
    </div>
  );
}

/** One of a few, or none: another click takes it away. */
export function Toggles({ options, value, choose }: { options: { value: string; name: string }[]; value: string | null; choose: (value: string | null) => void }) {
  return (
    <div className="toggles">
      {options.map((it) => (
        <button key={it.value} type="button" aria-pressed={it.value === value} onClick={() => choose(it.value === value ? null : it.value)}>
          {it.name}
        </button>
      ))}
    </div>
  );
}

export function Classes({ value, choose }: { value: string | null; choose: (value: string | null) => void }) {
  return (
    <div className={value ? "classes is-chosen" : "classes"}>
      {CLASSES.map((it) => (
        <button key={it} type="button" className={`of-${it}`} aria-pressed={it === value} aria-label={capital(it)} title={capital(it)} onClick={() => choose(it === value ? null : it)}>
          {LETTERS[it]}
        </button>
      ))}
    </div>
  );
}

export function Choice({ label, options, value, choose }: { label: string; options: Option[]; value: string | null; choose: (value: string | null) => void }) {
  return (
    <select aria-label={label} className={value === null ? undefined : "is-set"} value={value ?? ""} onChange={(event) => choose(event.currentTarget.value || null)}>
      {options.map((it) => (
        <option key={it.value} value={it.value ?? ""}>
          {it.name}
        </option>
      ))}
    </select>
  );
}

export const Check = ({ name, is, set }: { name: string; is: boolean; set: (is: boolean) => void }) => (
  <label className="check">
    <input type="checkbox" checked={is} onChange={(event) => set(event.currentTarget.checked)} />
    {name}
  </label>
);

/** "20-30" in the address. */
export function readLevels(text: string | null): [number, number] | null {
  const found = /^(\d+)-(\d+)$/.exec(text ?? "");
  return found ? [Number(found[1]), Number(found[2])] : null;
}

/** Two handles on one line. The list only changes when a handle is let go. */
export function Levels({ least, most, value, choose }: { least: number; most: number; value: [number, number] | null; choose: (value: string | null) => void }) {
  const [now, setNow] = useState<[number, number]>(value ?? [least, most]);
  useEffect(() => setNow(value ?? [least, most]), [value?.[0], value?.[1], least, most]);
  const [low, high] = now;
  const done = () => choose(low <= least && high >= most ? null : `${low}-${high}`);
  const at = (level: number) => `${((level - least) / (most - least)) * 100}%`;
  return (
    <div className="levels">
      <span>{low}</span>
      <div style={{ "--from": at(low), "--to": at(high) }}>
        <Slider aria-label="Lowest level" min={least} max={most} value={low} pull={(level) => setNow([Math.min(level, high), high])} done={done} />
        <Slider aria-label="Highest level" min={least} max={most} value={high} pull={(level) => setNow([low, Math.max(level, low)])} done={done} />
      </div>
      <span>{high}</span>
    </div>
  );
}

/** What is chosen on a page of the database, with the map and the mode of the bar. */
export interface Chosen {
  address: Address;
  set: (values: Values) => void;
  text: string;
  mode: Mode;
  setMode: (mode: Mode) => void;
  /** For the bar, when another map is chosen there. */
  choose: (map: MapOf | null, mode: Mode) => void;
}

/** `name` is that of a list. The page of one entry has none. */
export function useChosen(name?: string): Chosen {
  const address = useAddress(name);
  const { mode } = useNow();
  const set = (values: Values) => address.set(values);
  return {
    address,
    set,
    text: address.get("q") ?? "",
    mode,
    setMode: (mode) => {
      setNow({ mode });
      set({ mode });
    },
    choose: (map, mode) => {
      set({ mode, ...(address.has("map") || isWaiting ? { map: map?.slug ?? null } : {}) });
      isWaiting = false;
    },
  };
}
/** "On my map" was clicked before there was one. */
let isWaiting = false;

export function ModePart({ chosen }: { chosen: Chosen }) {
  return (
    <Part name="Mode">
      <div className="toggles">
        {(["normal", "hard"] as const).map((it) => (
          <button key={it} type="button" aria-pressed={it === chosen.mode} onClick={() => chosen.setMode(it)}>
            {capital(it)}
          </button>
        ))}
      </div>
    </Part>
  );
}
export const modeChip = (chosen: Chosen): Chip[] => (chosen.mode === "hard" ? [{ name: "Hard mode", clear: () => chosen.setMode("normal") }] : []);

/** The filters for a campaign, a region and the map of the bar. */
export function usePlaces({ address, set }: Chosen, maps: readonly MapOf[]) {
  const now = useNow();
  const named = (names: Iterable<string>, slug: string | null) => (slug === null ? null : ([...names].find((it) => slugOf(it) === slug) ?? null));
  const regions = useMemo(() => {
    const all = new Map<string, Set<string>>();
    for (const { region, campaign } of maps) if (region && campaign) all.set(campaign, (all.get(campaign) ?? new Set()).add(region));
    return all;
  }, [maps]);
  const campaign = named(CAMPAIGNS, address.get("campaign"));
  const inside = [...(campaign ? (regions.get(campaign) ?? []) : new Set([...regions.values()].flatMap((it) => [...it])))].sort((a, b) => a.localeCompare(b));
  const region = named(inside, address.get("region"));
  const map = maps.find((it) => it.slug === address.get("map")) ?? null;
  const wanted: WantedPlace = { campaign, region, map: map?.id ?? null };
  const chips: Chip[] = [
    ...(campaign ? [{ name: campaign, clear: { campaign: null, region: null } }] : []),
    ...(region ? [{ name: region, clear: { region: null } }] : []),
    ...(map ? [{ name: `On ${nameOfMap(map)}`, clear: { map: null } }] : []),
  ];
  const pick = (is: boolean) => {
    isWaiting = is && now.map === null;
    if (isWaiting) openMaps();
    else set({ map: is ? now.map : null });
  };
  return {
    wanted,
    chips,
    choices: (
      <>
        <Choice
          label="Campaign"
          options={[{ value: null, name: "All campaigns" }, ...CAMPAIGNS.map((it) => ({ value: slugOf(it), name: it }))]}
          value={campaign && slugOf(campaign)}
          choose={(value) => set({ campaign: value, region: null })}
        />
        <Choice
          label="Region"
          options={[{ value: null, name: "All regions" }, ...inside.map((it) => ({ value: slugOf(it), name: it }))]}
          value={region && slugOf(region)}
          choose={(value) => set({ region: value })}
        />
      </>
    ),
    mine: <Check name="On my map" is={map !== null} set={pick} />,
  };
}

// The page

/** Milliseconds after the last letter until the list and the address change. Safari allows only 100 changes of the address in half a minute. */
const WRITTEN = 220;

function useText(chosen: Chosen): [string, (text: string) => void] {
  const [text, setText] = useState(chosen.text);
  const timer = useRef(0);
  // Another page of the history, or "Clear all"
  useEffect(() => setText(chosen.text), [chosen.text]);
  useEffect(() => () => clearTimeout(timer.current), []);
  return [
    text,
    (next) => {
      setText(next);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => chosen.set({ q: next.trim() === "" ? null : next }), WRITTEN) as unknown as number;
    },
  ];
}

export function ListPage(props: {
  title: string;
  /** Links to other lists of the same kind. */
  ways?: ReactNode;
  hint: string;
  chosen: Chosen;
  chips: Chip[];
  /** "245 of 2,779 kinds" */
  counted: string;
  /** What the button of the sheet says: "Show 6 pets". */
  show: string;
  filters: ReactNode;
  note?: ReactNode;
  children: ReactNode;
}) {
  const { chosen, chips } = props;
  const isNarrow = useNarrow();
  const [text, write] = useText(chosen);
  const sheet = useRef<HTMLDialogElement>(null);
  const clear = () => {
    const kept = new Set(["mode", "sort"]);
    chosen.set(Object.fromEntries([...new URLSearchParams(location.search).keys()].filter((it) => !kept.has(it)).map((it) => [it, null])));
  };
  const clearable = chips.filter((it) => typeof it.clear !== "function").length > 0 || chosen.text !== "";
  const filters = (
    <>
      <div className="filters">{props.filters}</div>
      {props.note && <p className="note">{props.note}</p>}
    </>
  );
  return (
    <main className="list-page">
      <div className="top">
        <h1>{props.title}</h1>
        {props.ways}
        <label className="search-field">
          <Sign of="search" size={16} />
          <input type="search" aria-label={props.hint} placeholder={props.hint} autoComplete="off" spellCheck={false} value={text} onInput={(event) => write(event.currentTarget.value)} />
        </label>
        {isNarrow && (
          <button type="button" className={chips.length > 0 ? "has-filters" : undefined} onClick={() => sheet.current?.showModal()}>
            {chips.length > 0 ? `Filters, ${chips.length}` : "Filters"}
          </button>
        )}
        {(chips.length > 0 || clearable) && (
          <div className="chips">
            {chips.map((it) => (
              <button key={it.name} type="button" title={`Without "${it.name}"`} onClick={() => (typeof it.clear === "function" ? it.clear() : chosen.set(it.clear))}>
                {it.name}
                <Icon of="close" />
              </button>
            ))}
            {clearable && (
              <button type="button" className="plain" onClick={clear}>
                Clear all
              </button>
            )}
          </div>
        )}
        <span className="counted" role="status">{props.counted}</span>
      </div>
      {isNarrow ? (
        <dialog ref={sheet} className="sheet" aria-label="Filters" onClick={(event) => event.target === event.currentTarget && event.currentTarget.close()}>
          <div>
            <header>
              <h2>Filters</h2>
              <button type="button" className="ghost" disabled={!clearable} onClick={clear}>
                Clear all
              </button>
            </header>
            {filters}
            <footer>
              <button type="button" className="act" onClick={() => sheet.current?.close()}>
                {props.show}
              </button>
            </footer>
          </div>
        </dialog>
      ) : (
        <aside className="pane" aria-label="Filters">
          {filters}
        </aside>
      )}
      {props.children}
    </main>
  );
}

// The list

export interface Column<Row> {
  key: string;
  name: string;
  cell: (row: Row) => ReactNode;
  /** How the rows stand when they are sorted by this. */
  order?: (a: Row, b: Row) => number;
  isNumber?: boolean;
}

/** A row on a phone. */
export interface Short {
  picture: ReactNode;
  name: string;
  about: string;
  number?: string;
}

const SHOWN_AT_ONCE = 60;

/** The rows in the order that the address asks for. A minus turns it around. */
export function sorted<Row>(rows: Row[], columns: Column<Row>[], sort: string): Row[] {
  const order = columns.find((it) => it.key === sort.replace(/^-/, ""))?.order;
  if (!order) return rows;
  const all = [...rows].sort(order);
  return sort.startsWith("-") ? all.reverse() : all;
}

export function List<Row>(props: {
  rows: Row[];
  columns: Column<Row>[];
  /** The key of a column. */
  sort: string;
  chosen: Chosen;
  keyOf: (row: Row) => string;
  /** The map viewer with all its places, if there are any. */
  map: (row: Row) => string | null;
  details: (row: Row) => string;
  /** A click on a row opens its page, and not the map. */
  opensDetails?: boolean;
  short: (row: Row) => Short;
  foot: string;
  /** What it waits for, such as "Loading the teams". Null once it is there. */
  loading?: string | null;
  empty: string;
}) {
  const { rows, columns, chosen, keyOf } = props;
  const isNarrow = useNarrow();
  const [shown, setShown] = useState(SHOWN_AT_ONCE);
  const box = useRef<HTMLDivElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const sort = chosen.address.get("sort") ?? props.sort;
  const all = useMemo(() => sorted(rows, columns, sort), [rows, sort]);
  useEffect(() => {
    setShown(SHOWN_AT_ONCE);
    box.current?.scrollTo(0, 0);
  }, [all]);
  useEffect(() => {
    // The next rows are made shortly before one gets there
    const watcher = new IntersectionObserver((seen) => seen.some((it) => it.isIntersecting) && setShown((it) => it + SHOWN_AT_ONCE), { rootMargin: "600px" });
    watcher.observe(end.current!);
    return () => watcher.disconnect();
  }, [all, shown]);
  const some = all.slice(0, shown);
  const by = (key: string) => chosen.set({ sort: sort === key ? `-${key}` : key === props.sort ? null : key });
  const open = (event: MouseEvent, row: Row) => {
    if ((event.target as Element).closest("a, button, input") || getSelection()?.toString()) return;
    location.assign((props.opensDetails ? null : props.map(row)) ?? props.details(row));
  };
  return (
    <section className="pane list" aria-label="List">
      <div className="rows" ref={box}>
        {all.length === 0 && (props.loading ? <LoadingPart what={props.loading} isBig /> : <p className="empty">{props.empty}</p>)}
        {isNarrow ? (
          <ul>
            {some.map((row) => {
              const { picture, name, about, number } = props.short(row);
              return (
                <li key={keyOf(row)}>
                  <a href={props.details(row)}>
                    {picture}
                    <span>
                      <b>{name}</b>
                      <small>{about}</small>
                    </span>
                    {number && <i>{number}</i>}
                  </a>
                </li>
              );
            })}
          </ul>
        ) : (
          all.length > 0 && (
            <table>
              <thead>
                <tr>
                  {columns.map(({ key, name, order, isNumber }) => (
                    <th key={key} className={isNumber ? "number" : undefined} aria-sort={sort === key ? "ascending" : sort === `-${key}` ? "descending" : undefined}>
                      {order ? (
                        <button type="button" className="bare" aria-pressed={sort.replace(/^-/, "") === key} onClick={() => by(key)}>
                          {name}
                        </button>
                      ) : (
                        name
                      )}
                    </th>
                  ))}
                  <th />
                </tr>
              </thead>
              <tbody>
                {some.map((row) => {
                  const map = props.map(row);
                  return (
                    <tr key={keyOf(row)} onClick={(event) => open(event, row)}>
                      {columns.map(({ key, cell, isNumber }) => (
                        <td key={key} className={isNumber ? "number" : undefined}>
                          {cell(row)}
                        </td>
                      ))}
                      <td className="open">
                        {map && (
                          <a className="button" href={map}>
                            <Sign of="map" size={14} />
                            Map
                          </a>
                        )}
                        <a className="button" href={props.details(row)}>
                          Details
                        </a>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )
        )}
        <div ref={end} />
      </div>
      {!isNarrow && (
        <footer>
          <span>{props.foot}</span>
          {!props.loading && <span>{`${amount(Math.min(shown, all.length))} of ${amount(all.length)}`}</span>}
        </footer>
      )}
    </section>
  );
}
