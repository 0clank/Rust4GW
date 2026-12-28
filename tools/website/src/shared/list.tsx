// All teams and ways that people share: /shared

import { useEffect, useMemo, useState } from "react";
import { Check, Classes as ClassFilter, Lines, List, ListPage, Part, Toggles, usePlaces, type Chip, type Chosen, type Column } from "../database/frame";
import { Classes } from "../measured/maps";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { askShared } from "./calls";
import type { SharedRow } from "./shared";

export const Stars = ({ stars, ratings }: Pick<SharedRow, "stars" | "ratings">) =>
  stars === null ? (
    <span className="quiet">not rated yet</span>
  ) : (
    <span className="stars" title={`${stars.toFixed(1)} of 5 stars from ${count(ratings, "person", "people")}`}>
      <Sign of="star" size={14} />
      {stars.toFixed(1)}
      <small>{amount(ratings)}</small>
    </span>
  );

const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });
export const dayOf = (time: number) => day.format(time);

/** The order of the server is the best one: server/shared.ts */
type Row = SharedRow & { rank: number; place: MapOf | null };

const KINDS = [
  { value: "team", name: "Teams" },
  { value: "way", name: "Farm routes" },
];

export function SharedList({ maps, chosen }: { maps: readonly MapOf[]; chosen: Chosen }) {
  const { address, set } = chosen;
  const [all, setAll] = useState<SharedRow[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void askShared().then(setAll, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error))), []);
  const byPlace = usePlaces(chosen, maps);
  const rows = useMemo(() => {
    const places = new Map(maps.map((it) => [it.id, it]));
    return (all ?? []).map((it, rank): Row => ({ ...it, rank, place: places.get(it.map) ?? null }));
  }, [all]);

  const kind = KINDS.find((it) => it.value === address.get("kind")) ?? null;
  const profession = address.get("class");
  const mode = address.get("only");
  const isMine = address.has("mine");
  const { campaign, region, map } = byPlace.wanted;
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const found = rows.filter((it) => {
    const about = `${it.name} ${it.by} ${it.place?.name ?? ""}`.toLowerCase();
    return (
      (!kind || it.kind === kind.value) &&
      (!profession || it.classes[0] === profession) &&
      (!mode || it.mode === mode) &&
      (!isMine || it.isMine) &&
      (!campaign || it.place?.campaign === campaign) &&
      (!region || it.place?.region === region) &&
      (!map || it.map === map) &&
      words.every((word) => about.includes(word))
    );
  });

  const chips: Chip[] = [
    ...(kind ? [{ name: kind.name, clear: { kind: null } }] : []),
    ...(profession ? [{ name: `You play ${profession}`, clear: { class: null } }] : []),
    ...(mode ? [{ name: `${capital(mode)} mode`, clear: { only: null } }] : []),
    ...byPlace.chips,
    ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : []),
  ];
  const placeOf = ({ place, mode }: Row) => `${place ? nameOfMap(place) : "a map"}, ${mode}`;
  const byName = (a: Row, b: Row) => a.name.localeCompare(b.name);
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: byName,
      cell: (it) => (
        <span className="named">
          <Sign of={it.kind === "team" ? "team" : "route"} size={17} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by}</span>
          </span>
        </span>
      ),
    },
    { key: "classes", name: "Classes", cell: (it) => <Classes of={it.classes} /> },
    { key: "map", name: "Map", order: (a, b) => placeOf(a).localeCompare(placeOf(b)), cell: placeOf },
    { key: "rank", name: "Rating", order: (a, b) => a.rank - b.rank, cell: (it) => <Stars {...it} /> },
    { key: "copies", name: "Copies", isNumber: true, order: (a, b) => b.copies - a.copies, cell: (it) => amount(it.copies) },
    { key: "changed", name: "Changed", isNumber: true, order: (a, b) => b.changedAt - a.changedAt, cell: (it) => dayOf(it.changedAt) },
  ];

  return (
    <ListPage
      title="Shared teams and routes"
      hint="Name, player or map"
      chosen={chosen}
      chips={chips}
      counted={all ? (found.length === rows.length ? count(rows.length, "entry", "entries") : `${found.length} of ${count(rows.length, "entry", "entries")}`) : ""}
      show={`Show ${count(found.length, "entry", "entries")}`}
      note={'"Share" in the build editor and in the route planner puts yours in here.'}
      filters={
        <>
          <Part name="What">
            <Lines options={[{ value: null, name: "All" }, ...KINDS].map((it) => ({ ...it, count: rows.filter((row) => it.value === null || row.kind === it.value).length }))} value={kind?.value ?? null} choose={(value) => set({ kind: value })} />
          </Part>
          <Part name="You play">
            <ClassFilter value={profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Mode">
            <Toggles options={[{ value: "normal", name: "Normal" }, { value: "hard", name: "Hard" }]} value={mode} choose={(value) => set({ only: value })} />
          </Part>
          <Part name="Where">{byPlace.choices}</Part>
          <Part name="Only">
            <Check name="What I have shared" is={isMine} set={(is) => set({ mine: is ? "1" : null })} />
            {byPlace.mine}
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="rank"
        chosen={chosen}
        keyOf={(it) => it.id}
        map={() => null}
        details={(it) => linkTo("shared", it.id)}
        short={(it) => ({ picture: <Sign of={it.kind === "team" ? "team" : "route"} size={20} />, name: it.name, about: `${placeOf(it)}, by ${it.by}`, ...(it.stars === null ? {} : { number: it.stars.toFixed(1) }) })}
        foot="The best ones are first. One vote alone does not count much."
        empty={failed ? `They could not be loaded. ${failed}` : all === null ? "Loading" : rows.length === 0 ? 'Nobody has shared anything yet. Be the first: "Share" is in the build editor and in the route planner.' : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}
