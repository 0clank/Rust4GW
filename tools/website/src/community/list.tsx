// All routes that people share, and those of bots: /routes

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
import { ALL_FARMED, FARMED, type Farmed } from "./farmed";
import { placesFrom, type PlaceOfRoute } from "./places";
import type { RouteList, RouteRow } from "./routes";

/** For those of which nobody has said what one farms there. */
const ELSE = "else";
const CATEGORIES: readonly (Farmed | typeof ELSE)[] = [...ALL_FARMED, ELSE];
const nameOf = (it: Farmed | typeof ELSE) => (it === ELSE ? "Something else" : FARMED[it].name);
const isFor = ({ gives }: Pick<RouteRow, "gives">, wanted: Farmed | typeof ELSE) => (wanted === ELSE ? gives.length === 0 : gives.includes(wanted));
const mainOf = ({ gives }: Pick<RouteRow, "gives">) => gives[0] ?? ELSE;

/** More classes than this only say that the class does not matter. */
const MOST_CLASSES = 5;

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

  const wanted = CATEGORIES.find((it) => it === address.get("for")) ?? null;
  const profession = address.get("class");
  const mode = address.get("only");
  const isMine = address.has("mine");
  const { campaign, region, map } = byPlace.wanted;
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const found = rows.filter((it) => {
    const about = `${it.name} ${it.by} ${it.where}`.toLowerCase();
    return (
      (!wanted || isFor(it, wanted)) &&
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
    ...(wanted ? [{ name: nameOf(wanted), clear: { for: null } }] : []),
    ...(profession ? [{ name: `You play ${profession}`, clear: { class: null } }] : []),
    ...(mode ? [{ name: `${capital(mode)} mode`, clear: { only: null } }] : []),
    ...byPlace.chips,
    ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : []),
  ];
  // Most of the time somebody has said it for all
  const offered = CATEGORIES.filter((it) => it !== ELSE || it === wanted || rows.some((row) => isFor(row, it)));
  const last = (it: number | null) => it ?? Infinity;
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: (a, b) => a.name.localeCompare(b.name),
      cell: (it) => (
        <span className="named">
          <Sign of={it.isOurs ? "swords" : "route"} size={17} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by}</span>
          </span>
        </span>
      ),
    },
    {
      key: "for",
      name: "For",
      order: (a, b) => CATEGORIES.indexOf(mainOf(a)) - CATEGORIES.indexOf(mainOf(b)),
      cell: (it) => (
        <span>
          {it.gives[0] && FARMED[it.gives[0]].name}
          {it.gives.length > 1 && <span className="quiet">, {it.gives.slice(1).map((more) => FARMED[more].of).join(", ")}</span>}
        </span>
      ),
    },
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
    { key: "rank", name: "Rating", order: (a, b) => a.rank - b.rank, cell: (it) => <Stars {...it} /> },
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
      note={'"Share it" in the route planner puts yours in here. You say there what it is for.'}
      filters={
        <>
          <Part name="What to farm">
            <Lines
              options={[{ value: null, name: "All", count: all ? rows.length : undefined }, ...offered.map((it) => ({ value: it, name: nameOf(it), count: all ? rows.filter((row) => isFor(row, it)).length : undefined }))]}
              value={wanted}
              choose={(value) => set({ for: value })}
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
          picture: <Sign of={it.isOurs ? "swords" : "route"} size={20} />,
          name: it.name,
          about: [...(it.gives[0] ? [FARMED[it.gives[0]].name] : []), `by ${it.by}`, ...(it.seconds === null ? [] : [timeOf(it.seconds)]), it.where].join(", "),
          ...(it.stars === null ? {} : { number: it.stars.toFixed(1) }),
        })}
        foot="The best ones are first. One vote alone does not count much. Quests and missions are in the campaign."
        loading={all === null && !failed ? "Loading the routes" : null}
        empty={failed ? `They could not be loaded. ${failed}` : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}
