// All teams that people share: /teams. Ways are among the routes: src/community

import { useEffect, useMemo, useState } from "react";
import { Check, Classes as ClassFilter, List, ListPage, Part, Toggles, usePlaces, type Chip, type Chosen, type Column } from "../database/frame";
import { Worked } from "../comments/said";
import { Classes } from "../measured/maps";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { askShared } from "./calls";
import { ANY_MAP, type SharedRow } from "./shared";
import { Ways } from "./ways";

export const Stars = ({ stars, ratings }: Pick<SharedRow, "stars" | "ratings">) =>
  stars === null ? (
    <span className="quiet stars">not rated yet</span>
  ) : (
    <span className="stars" title={`${stars.toFixed(1)} of 5 stars from ${count(ratings, "person", "people")}`}>
      <Sign of="star" size={14} />
      {stars.toFixed(1)}
      <small>{amount(ratings)}</small>
    </span>
  );

const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });
export const dayOf = (time: number) => day.format(time);

/** One voice alone does not count much, as with the stars. */
const trust = ({ said }: SharedRow) => (said ? (said.worked + 1) / (said.all + 2) : 0);

/** The order of the server is the best one: server/shared.ts */
type Row = SharedRow & { rank: number; place: MapOf | null };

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

  const profession = address.get("class");
  const mode = address.get("only");
  const isMine = address.has("mine");
  const isForAny = address.has("any");
  const { campaign, region, map } = byPlace.wanted;
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const found = rows.filter((it) => {
    const isGeneral = it.map === ANY_MAP;
    const about = `${it.name} ${it.by} ${it.place?.name ?? ""}`.toLowerCase();
    return (
      (!profession || it.classes[0] === profession) &&
      (!mode || isGeneral || it.mode === mode) &&
      (!isMine || it.isMine) &&
      (!isForAny || isGeneral) &&
      (isGeneral || ((!campaign || it.place?.campaign === campaign) && (!region || it.place?.region === region) && (!map || it.map === map))) &&
      words.every((word) => about.includes(word))
    );
  });

  const chips: Chip[] = [
    ...(profession ? [{ name: `You play ${profession}`, clear: { class: null } }] : []),
    ...(mode ? [{ name: `${capital(mode)} mode`, clear: { only: null } }] : []),
    ...byPlace.chips,
    ...(isForAny ? [{ name: "For any map", clear: { any: null } }] : []),
    ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : []),
  ];
  const placeOf = ({ map, place, mode }: Row) => (map === ANY_MAP ? "any map" : `${place ? nameOfMap(place) : "a map"}, ${mode}`);
  const byName = (a: Row, b: Row) => a.name.localeCompare(b.name);
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: byName,
      cell: (it) => (
        <span className="named">
          <Sign of="team" size={17} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by}</span>
          </span>
        </span>
      ),
    },
    { key: "classes", name: "Classes", cell: (it) => <Classes of={it.classes} /> },
    { key: "map", name: "Map", order: (a, b) => placeOf(a).localeCompare(placeOf(b)), cell: placeOf },
    { key: "rank", name: "Rating", order: (a, b) => a.rank - b.rank, cell: (it) => <Stars {...it} /> },
    { key: "game", name: "In the game", order: (a, b) => trust(b) - trust(a), cell: (it) => <Worked of={it.said} /> },
    { key: "copies", name: "Copies", isNumber: true, order: (a, b) => b.copies - a.copies, cell: (it) => amount(it.copies) },
    { key: "changed", name: "Changed", isNumber: true, order: (a, b) => b.changedAt - a.changedAt, cell: (it) => dayOf(it.changedAt) },
  ];

  return (
    <ListPage
      title="Teams"
      ways={<Ways at="teams" />}
      hint="Name, player or map"
      chosen={chosen}
      chips={chips}
      counted={all ? (found.length === rows.length ? count(rows.length, "team") : `${found.length} of ${count(rows.length, "team")}`) : ""}
      show={`Show ${count(found.length, "team")}`}
      note={'"Share" in the build editor puts yours in here.'}
      filters={
        <>
          <Part name="You play">
            <ClassFilter value={profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Mode">
            <Toggles options={[{ value: "normal", name: "Normal" }, { value: "hard", name: "Hard" }]} value={mode} choose={(value) => set({ only: value })} />
          </Part>
          <Part name="Where">{byPlace.choices}</Part>
          <Part name="Only">
            <Check name="For any map" is={isForAny} set={(is) => set({ any: is ? "1" : null })} />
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
        details={(it) => linkTo("teams", it.id)}
        short={(it) => ({ picture: <Sign of="team" size={20} />, name: it.name, about: `${placeOf(it)}, by ${it.by}`, ...(it.stars === null ? {} : { number: it.stars.toFixed(1) }) })}
        foot="The best ones are first. One vote alone does not count much."
        loading={all === null && !failed ? "Loading the teams" : null}
        empty={failed ? `They could not be loaded. ${failed}` : rows.length === 0 ? 'Nobody has shared a team yet. Be the first: "Share" is in the build editor.' : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}
