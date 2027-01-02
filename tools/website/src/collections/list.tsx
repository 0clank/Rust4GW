// All collections of teams, those of players and ours: /collections

import { useEffect, useMemo, useState } from "react";
import { me } from "../account/me";
import { Check, Classes as ClassFilter, Lines, List, ListPage, Part, Toggles, usePlaces, type Chip, type Chosen, type Column } from "../database/frame";
import { Classes } from "../measured/maps";
import { dayOf } from "../shared/list";
import { Ways } from "../shared/ways";
import { ANY_MAP } from "../shared/shared";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { amount, capital, count, whyOf } from "../site/words";
import { askCollections } from "./calls";
import type { CollectionRow } from "./collections";
import { MakeOne } from "./make";

const BY = [
  { value: "players", name: "Of players" },
  { value: "ours", name: "Our own" },
];
/** More maps than this are told by their campaigns. */
const FEW = 2;

/** The order of the server is the usual one: server/collections.ts */
type Row = CollectionRow & { rank: number; places: MapOf[]; where: string };

function whereOf(places: readonly MapOf[], all: number, isGeneral: boolean): string {
  if (isGeneral) return all === 0 ? "any map" : `any map, and ${whereOf(places, all, false)}`;
  if (places.length > 0 && places.length <= FEW && places.length === all) return places.map(nameOfMap).join(", ");
  const campaigns = [...new Set(places.map((it) => it.campaign).filter((it) => it !== null))];
  return [count(all, "map"), ...(campaigns.length > 0 ? [campaigns.join(", ")] : [])].join(", ");
}

export function CollectionList({ maps, chosen }: { maps: readonly MapOf[]; chosen: Chosen }) {
  const { address, set } = chosen;
  const [all, setAll] = useState<CollectionRow[] | null>(null);
  const [failed, setFailed] = useState("");
  const [isMaking, setMaking] = useState(false);
  useEffect(() => void askCollections().then(setAll, (error: unknown) => setFailed(whyOf(error))), []);
  const byPlace = usePlaces(chosen, maps);
  const rows = useMemo(() => {
    const known = new Map(maps.map((it) => [it.id, it]));
    return (all ?? []).map((it, rank): Row => {
      const places = it.maps.flatMap((id) => known.get(id) ?? []);
      const isGeneral = it.maps.includes(ANY_MAP);
      return { ...it, rank, places, where: whereOf(places, it.maps.length - Number(isGeneral), isGeneral) };
    });
  }, [all]);

  const by = BY.find((it) => it.value === address.get("by")) ?? null;
  const profession = address.get("class");
  const mode = address.get("only");
  const isMine = address.has("mine");
  const isSaved = address.has("saved");
  const { campaign, region, map } = byPlace.wanted;
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const isBy = (it: Row, value: string | null) => value === null || (value === "ours") === (it.by === null);
  const found = rows.filter((it) => {
    const about = `${it.name} ${it.by ?? "Rust4GW"} ${it.places.map((place) => place.name).join(" ")}`.toLowerCase();
    return (
      isBy(it, by?.value ?? null) &&
      (!profession || it.classes.includes(profession)) &&
      (!mode || it.modes.some((one) => one === mode)) &&
      (!isMine || it.isMine) &&
      (!isSaved || it.isSaved) &&
      (!campaign || it.maps.includes(ANY_MAP) || it.places.some((place) => place.campaign === campaign)) &&
      (!region || it.maps.includes(ANY_MAP) || it.places.some((place) => place.region === region)) &&
      (!map || it.maps.includes(ANY_MAP) || it.maps.includes(map)) &&
      words.every((word) => about.includes(word))
    );
  });

  const chips: Chip[] = [
    ...(by ? [{ name: by.name, clear: { by: null } }] : []),
    ...(profession ? [{ name: `You play ${profession}`, clear: { class: null } }] : []),
    ...(mode ? [{ name: `${capital(mode)} mode`, clear: { only: null } }] : []),
    ...byPlace.chips,
    ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : []),
    ...(isSaved ? [{ name: "Saved", clear: { saved: null } }] : []),
  ];
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: (a, b) => a.name.localeCompare(b.name),
      cell: (it) => (
        <span className="named">
          <Sign of="stack" size={17} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by ?? "Rust4GW"}</span>
          </span>
        </span>
      ),
    },
    { key: "teams", name: "Teams", isNumber: true, order: (a, b) => b.teams - a.teams, cell: (it) => amount(it.teams) },
    { key: "where", name: "For", order: (a, b) => a.where.localeCompare(b.where), cell: (it) => it.teams > 0 && <span title={it.places.map((place) => place.name).join(", ")}>{it.where}{it.modes.length === 1 && <span className="quiet">, {it.modes[0]}</span>}</span> },
    { key: "classes", name: "You play", cell: (it) => <Classes of={it.classes} /> },
    { key: "rank", name: "Saved", isNumber: true, order: (a, b) => a.rank - b.rank, cell: (it) => (it.by === null ? <span className="quiet">our own</span> : amount(it.saved)) },
    { key: "changed", name: "Changed", isNumber: true, order: (a, b) => (b.changedAt ?? 0) - (a.changedAt ?? 0), cell: (it) => (it.changedAt === null ? <span className="quiet">by itself</span> : dayOf(it.changedAt)) },
  ];

  return (
    <>
      <ListPage
        title="Collections"
        ways={<Ways at="collections" />}
        hint="Name, player or map"
        chosen={chosen}
        chips={chips}
        counted={all ? (found.length === rows.length ? count(rows.length, "collection") : `${found.length} of ${count(rows.length, "collection")}`) : ""}
        show={`Show ${count(found.length, "collection")}`}
        note={
          <button type="button" className="button is-main new-collection" onClick={() => setMaking(true)}>
            Make a collection
          </button>
        }
        filters={
          <>
            <Part name="From">
              <Lines options={[{ value: null, name: "All" }, ...BY].map((it) => ({ ...it, count: all ? rows.filter((row) => isBy(row, it.value)).length : undefined }))} value={by?.value ?? null} choose={(value) => set({ by: value })} />
            </Part>
            <Part name="Has a team for">
              <ClassFilter value={profession} choose={(value) => set({ class: value })} />
              <Toggles options={[{ value: "normal", name: "Normal" }, { value: "hard", name: "Hard" }]} value={mode} choose={(value) => set({ only: value })} />
              {byPlace.choices}
              {byPlace.mine}
            </Part>
            {me().user && (
              <Part name="Only">
                <Check name="What I have made" is={isMine} set={(is) => set({ mine: is ? "1" : null })} />
                <Check name="What I have saved" is={isSaved} set={(is) => set({ saved: is ? "1" : null })} />
              </Part>
            )}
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
          details={(it) => linkTo("collections", it.id)}
          short={(it) => ({ picture: <Sign of="stack" size={20} />, name: it.name, about: `${count(it.teams, "team")}, by ${it.by ?? "Rust4GW"}`, ...(it.saved > 0 ? { number: amount(it.saved) } : {}) })}
          foot="Those that the most people have saved are first, and ours are last."
          loading={all === null && !failed ? "Loading the collections" : null}
          empty={failed ? `They could not be loaded. ${failed}` : "Nothing is like that. Take a filter away."}
        />
      </ListPage>
      {/* On a phone the one beside the filters is hidden with them */}
      <button type="button" className="button is-main new-on-phone" onClick={() => setMaking(true)}>
        Make a collection
      </button>
      {isMaking && <MakeOne close={() => setMaking(false)} />}
    </>
  );
}
