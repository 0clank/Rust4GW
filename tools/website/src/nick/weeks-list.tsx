// All weeks of Nicholas from now on, until he begins again.

import { useState } from "react";
import { ItemTile, Sign } from "../site/ui";
import { amount as written, count } from "../site/words";
import type { NickRow } from "./nick";
import { linkToWeek } from "./page";
import { MOST_GIFTS, startOf } from "./weeks";

/** Before somebody asks for more or looks for something. */
const SHOWN = 12;
const dateOf = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });

const isLike = ({ item, map, region, campaign, farm }: NickRow, words: readonly string[]) => {
  const all = [item, map, region, campaign, farm].join(" ").toLowerCase();
  return words.every((it) => all.includes(it));
};

export function AllWeeks({ rows, now, shown }: { rows: readonly NickRow[]; now: number; shown: number }) {
  const [search, setSearch] = useState("");
  const [isOnlySolo, onlySolo] = useState(false);
  const [isAll, showAll] = useState(false);
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const found = rows
    .map((row) => ({ row, from: startOf(row, now) }))
    .sort((a, b) => a.from - b.from)
    .filter(({ row }) => (!isOnlySolo || row.isSolo) && isLike(row, words));
  const some = isAll || words.length > 0 ? found : found.slice(0, SHOWN);
  return (
    <section className="pane all-weeks" aria-label="All weeks">
      <div className="head">
        <h2>All weeks</h2>
        <small>{count(found.length, "set")}</small>
      </div>
      <div className="choose-weeks">
        <label className="search-field">
          <Sign of="search" />
          <input type="search" value={search} placeholder="Item or map" aria-label="Look for an item or a map" onChange={(event) => setSearch(event.target.value)} />
        </label>
        <div className="toggles">
          <button type="button" aria-pressed={isOnlySolo} onClick={() => onlySolo(!isOnlySolo)}>
            Only solo farms
          </button>
        </div>
      </div>
      <div className="scrolls-x">
        <table>
          <thead>
            <tr>
              <th>From</th>
              <th>Set</th>
              <th>Nicholas is in</th>
              <th>Farm it in</th>
            </tr>
          </thead>
          <tbody>
            {some.map(({ row, from }) => (
              <tr key={row.at} className={from === shown ? "shown" : undefined}>
                <td>{from <= now ? "This week" : dateOf.format(from)}</td>
                <td>
                  <a href={linkToWeek(from, now)}>
                    <ItemTile name={row.item} />
                    {`${written(row.amount * MOST_GIFTS)} ${row.item}`}
                  </a>
                </td>
                <td data-kind="Nicholas in">{row.map}</td>
                <td data-kind="Farm in">
                  {row.farm ?? "Made or bought"}
                  {row.isSolo && <i className="is-solo">Solo</i>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {some.length === 0 && <p className="empty">None of his sets is like that.</p>}
      {some.length < found.length && (
        <footer>
          <button type="button" className="ghost" onClick={() => showAll(true)}>
            {`Show all ${found.length}`}
          </button>
        </footer>
      )}
    </section>
  );
}
