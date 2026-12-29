// All routes of ours and of everybody who shares one: /routes

import { useEffect, useMemo, useState } from "react";
import { Check, Classes as ClassFilter, Lines, List, ListPage, Part, Toggles, usePlaces, type Chip, type Chosen, type Column } from "../database/frame";
import { Classes } from "../measured/maps";
import { Stars } from "../shared/list";
import { Ways } from "../shared/ways";
import type { MapOf } from "../site/data";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { askRoutes } from "./calls";
import { placesFrom, type PlaceOfRoute } from "./places";
import { ROUTE_KINDS, type ListedKind, type RouteList, type RouteRow } from "./routes";

const KINDS: ListedKind[] = ["farm", "vanquish"];

/** More classes than this only say that the class does not matter. */
const MOST_CLASSES = 5;

const BY = [
  { value: "players", name: "Of players" },
  { value: "ours", name: "Our own" },
];

export const timeOf = (seconds: number) => (seconds < 90 ? `${Math.round(seconds)} s` : `${amount(Math.round(seconds / 30) / 2)} min`);

/** The order of the server is the usual one: server/routes.ts */
type Row = RouteRow & { rank: number; places: PlaceOfRoute[]; where: string };

export function Routes({ maps, chosen }: { maps: readonly MapOf[]; chosen: Chosen }) {
  const { address, set } = chosen;
  const [all, setAll] = useState<RouteList | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void askRoutes().then(setAll, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error))), []);
  const byPlace = usePlaces(chosen, maps);
  const rows = useMemo(() => {
    const placeOf = placesFrom(maps, all?.unseen ?? {});
    return (all?.rows ?? []).map((it, rank): Row => {
      const places = it.maps.map((map) => placeOf(map));
      return { ...it, rank, places, where: places.map((place) => place.name).join(", ") };
    });
  }, [all]);

  const kind = KINDS.find((it) => it === address.get("kind")) ?? null;
  const by = BY.find((it) => it.value === address.get("by")) ?? null;
  const profession = address.get("class");
  const mode = address.get("only");
  const isMine = address.has("mine");
  const { campaign, region, map } = byPlace.wanted;
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const isBy = (it: Row, value: string | null) => value === null || (value === "ours") === (it.by === null);
  const found = rows.filter((it) => {
    const about = `${it.name} ${it.by ?? "Rust4GW"} ${it.where}`.toLowerCase();
    return (
      (!kind || it.kind === kind) &&
      isBy(it, by?.value ?? null) &&
      (!profession || it.classes.includes(profession)) &&
      (!mode || it.mode === mode) &&
      (!isMine || it.isMine) &&
      (!campaign || it.places.some((place) => place.campaign === campaign)) &&
      (!region || it.places.some((place) => place.region === region)) &&
      (!map || it.maps.includes(map)) &&
      words.every((word) => about.includes(word))
    );
  });

  const chips: Chip[] = [
    ...(kind ? [{ name: ROUTE_KINDS[kind].many, clear: { kind: null } }] : []),
    ...(by ? [{ name: by.name, clear: { by: null } }] : []),
    ...(profession ? [{ name: `You play ${profession}`, clear: { class: null } }] : []),
    ...(mode ? [{ name: `${capital(mode)} mode`, clear: { only: null } }] : []),
    ...byPlace.chips,
    ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : []),
  ];
  const last = (it: number | null) => it ?? Infinity;
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: (a, b) => a.name.localeCompare(b.name),
      cell: (it) => (
        <span className="named">
          <Sign of={it.by === null ? "swords" : "route"} size={17} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by ?? "Rust4GW"}</span>
          </span>
        </span>
      ),
    },
    { key: "kind", name: "For", order: (a, b) => a.kind.localeCompare(b.kind), cell: (it) => ROUTE_KINDS[it.kind].one },
    {
      key: "map",
      name: "Map",
      order: (a, b) => a.where.localeCompare(b.where),
      cell: (it) => (
        <span title={it.where}>
          {it.places.length > 2 ? `${it.places[0]!.name} and ${it.places.length - 1} more` : it.where}
          {it.mode === "hard" && <span className="quiet">, hard</span>}
        </span>
      ),
    },
    { key: "classes", name: "Class", cell: (it) => (it.classes.length > MOST_CLASSES ? <span className="quiet">any</span> : <Classes of={it.classes} />) },
    { key: "time", name: "A run", isNumber: true, order: (a, b) => last(a.seconds) - last(b.seconds), cell: (it) => (it.seconds === null ? "" : timeOf(it.seconds)) },
    { key: "rank", name: "Rating", order: (a, b) => a.rank - b.rank, cell: (it) => (it.by === null ? <span className="quiet">our own</span> : <Stars {...it} />) },
  ];

  return (
    <ListPage
      title="Routes"
      ways={<Ways at="routes" />}
      hint="Name, player or map"
      chosen={chosen}
      chips={chips}
      counted={all ? (found.length === rows.length ? count(rows.length, "route") : `${found.length} of ${count(rows.length, "route")}`) : ""}
      show={`Show ${count(found.length, "route")}`}
      note={'"Share it" in the route planner puts yours in here.'}
      filters={
        <>
          <Part name="From">
            <Lines options={[{ value: null, name: "All" }, ...BY].map((it) => ({ ...it, count: all ? rows.filter((row) => isBy(row, it.value)).length : undefined }))} value={by?.value ?? null} choose={(value) => set({ by: value })} />
          </Part>
          <Part name="For">
            <Lines
              options={[{ value: null, name: "All" }, ...KINDS.map((it) => ({ value: it, name: ROUTE_KINDS[it].many }))].map((it) => ({ ...it, count: all ? rows.filter((row) => it.value === null || row.kind === it.value).length : undefined }))}
              value={kind}
              choose={(value) => set({ kind: value })}
            />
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
        details={(it) => linkTo("routes", it.id)}
        short={(it) => ({
          picture: <Sign of={it.by === null ? "swords" : "route"} size={20} />,
          name: it.name,
          about: [`by ${it.by ?? "Rust4GW"}`, ...(it.seconds === null ? [] : [timeOf(it.seconds)]), it.where].join(", "),
          ...(it.stars === null ? {} : { number: it.stars.toFixed(1) }),
        })}
        foot="The best ones of players are first, and then come ours, farms before vanquishes. Quests and missions are in the campaign."
        loading={all === null && !failed ? "Loading the routes" : null}
        empty={failed ? `They could not be loaded. ${failed}` : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}
