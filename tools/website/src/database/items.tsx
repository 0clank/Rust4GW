// The list of all items: /items

import { useMemo } from "react";
import { slugOf, type Files, type ItemOf, type NpcOf, type Ware } from "../site/data";
import { linkTo } from "../site/now";
import { ItemTile } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { Check, Choice, Classes, Lines, List, ListPage, ModePart, modeChip, Part, Toggles, usePlaces, type Chip, type Chosen, type Column } from "./frame";
import { dropKind, foeRows, isWantedItem, itemRows, type DropKind, type Got, type ItemRow, type WantedItem } from "./model";
import { DROP_KINDS, GOT, some } from "./words";

export type ItemFiles = Pick<Files, "maps" | "foes" | "items" | "npcs">;

/** Everything about the items that more than one page asks for. */
export function useItems(files: ItemFiles, mode: Chosen["mode"]) {
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const foes = useMemo(() => foeRows(files.foes, maps, mode), [mode]);
  const rows = useMemo(() => itemRows(files.items.items, foes, maps, mode), [foes]);
  const npcs = useMemo(() => new Map(files.npcs.npcs.map((it) => [it.slug, it])), []);
  return { maps, foes, rows, npcs };
}

/** What a collector gives for an item. */
export const waresFor = (npc: NpcOf, item: string): Ware[] => npc.wares.filter((it) => it.costs.some(([name]) => name === item));

/** Everybody who takes an item, those with the most for it first. */
export const takersOf = (item: ItemOf, npcs: ReadonlyMap<string, NpcOf>): { npc: NpcOf; wares: Ware[] }[] =>
  item.taken.flatMap(([slug]) => {
    const npc = npcs.get(slug);
    return npc ? [{ npc, wares: waresFor(npc, item.name) }] : [];
  });

const byName = (a: ItemRow, b: ItemRow) => a.item.name.localeCompare(b.item.name);

/** The map viewer with everybody who drops it. */
export const mapOfItem = ({ item, where }: ItemRow, mode: string) => (where.maps.size > 0 ? linkTo("map-viewer", null, { drops: item.slug, mode }) : null);

function forIt({ taken }: ItemOf): string {
  if (taken.length === 0) return "";
  return `${count(taken.length, "collector")}, ${count(taken.reduce((sum, [, things]) => sum + things, 0), "thing")}`;
}

export function ItemsPage({ files, chosen }: { files: ItemFiles; chosen: Chosen }) {
  const { address, set, mode } = chosen;
  const { rows, npcs } = useItems(files, mode);
  const byPlace = usePlaces(chosen, files.maps.maps);
  const creatures = useMemo(() => [...new Set(files.foes.foes.flatMap((it) => (it.creature && it.drops.length > 0 ? [it.creature] : [])))].sort((a, b) => a.localeCompare(b)), []);
  const kinds = useMemo(() => Map.groupBy(rows, ({ item }) => dropKind(item)), [rows]);
  const wares = useMemo(() => new Map(rows.map(({ item }) => [item, takersOf(item, npcs).flatMap((it) => it.wares)])), []);

  const asked = address.get("kind");
  const kind = asked !== null && asked in DROP_KINDS ? (asked as DropKind) : null;
  const creature = creatures.find((it) => slugOf(it) === address.get("creature")) ?? null;
  const given = address.get("gives");
  const gets = given !== null && given in GOT ? (given as Exclude<Got, "other">) : null;
  const wanted: WantedItem = {
    ...byPlace.wanted,
    text: chosen.text,
    kind,
    creature,
    profession: address.get("class"),
    gets,
    fromBoss: address.has("boss"),
    isRecorded: address.has("recorded"),
  };
  const found = useMemo(() => rows.filter((it) => isWantedItem(it, wanted, (item) => wares.get(item) ?? [])), [rows, JSON.stringify(wanted)]);

  const chips: Chip[] = [
    ...(kind ? [{ name: DROP_KINDS[kind].name, clear: { kind: null } }] : []),
    ...byPlace.chips,
    ...(creature ? [{ name: `From: ${creature}`, clear: { creature: null } }] : []),
    ...(wanted.profession ? [{ name: `From: ${capital(wanted.profession)}`, clear: { class: null } }] : []),
    ...(gets ? [{ name: `You get: ${GOT[gets]}`, clear: { gives: null } }] : []),
    ...(wanted.fromBoss ? [{ name: "From bosses", clear: { boss: null } }] : []),
    ...(wanted.isRecorded ? [{ name: "On recorded maps", clear: { recorded: null } }] : []),
    ...modeChip(chosen),
  ];

  const columns: Column<ItemRow>[] = [
    {
      key: "name",
      name: "Item",
      order: byName,
      cell: ({ item }) => (
        <span className="named">
          <ItemTile name={item.name} kind={item.kind} />
          <b>{item.name}</b>
        </span>
      ),
    },
    {
      key: "by",
      name: "Dropped by",
      cell: ({ from }) => {
        const [first, ...others] = new Set(from.map(({ row }) => row.foe.name));
        return (
          <>
            {first}
            {others.length > 0 && <span className="quiet">{` and ${others.length} more`}</span>}
          </>
        );
      },
    },
    { key: "foes", name: "Foes that drop it", isNumber: true, order: (a, b) => b.spots - a.spots || b.from.length - a.from.length || b.item.taken.length - a.item.taken.length || byName(a, b), cell: ({ spots }) => (spots > 0 ? amount(spots) : "") },
    {
      key: "map",
      name: "Best map",
      cell: ({ on: [best] }) =>
        best && (
          <>
            {best.map.name}
            <span className="quiet">{` ${best.count}`}</span>
          </>
        ),
    },
    { key: "for", name: "What you get for it", order: (a, b) => b.item.taken.length - a.item.taken.length || byName(a, b), cell: ({ item }) => <span className="quiet">{forIt(item)}</span> },
  ];

  return (
    <ListPage
      title="Items"
      hint="Name of an item, or who drops it"
      chosen={chosen}
      chips={chips}
      counted={found.length === rows.length ? count(rows.length, "item") : `${amount(found.length)} of ${count(rows.length, "item")}`}
      show={`Show ${count(found.length, "item")}`}
      note="Pictures come straight from the Guild Wars Wiki."
      filters={
        <>
          <Part name="Kind">
            <Lines
              options={[
                { value: null, name: "All", count: rows.length },
                ...(Object.keys(DROP_KINDS) as DropKind[]).map((it) => ({ value: it, name: DROP_KINDS[it].name, count: kinds.get(it)?.length ?? 0 })),
              ]}
              value={kind}
              choose={(value) => set({ kind: value })}
            />
          </Part>
          <Part name="Dropped in">
            {byPlace.choices}
            {byPlace.mine}
          </Part>
          <Part name="Dropped by">
            <Choice
              label="Creature"
              options={[{ value: null, name: "Any creature" }, ...creatures.map((it) => ({ value: slugOf(it), name: it }))]}
              value={creature && slugOf(creature)}
              choose={(value) => set({ creature: value })}
            />
            <Classes value={wanted.profession} choose={(value) => set({ class: value })} />
          </Part>
          <ModePart chosen={chosen} />
          <Part name="You get for it">
            <Toggles options={Object.entries(GOT).map(([value, name]) => ({ value, name }))} value={gets} choose={(value) => set({ gives: value })} />
          </Part>
          <Part name="Only">
            <Check name="From bosses" is={wanted.fromBoss} set={(is) => set({ boss: is ? "1" : null })} />
            <Check name="On recorded maps" is={wanted.isRecorded} set={(is) => set({ recorded: is ? "1" : null })} />
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="foes"
        chosen={chosen}
        keyOf={({ item }) => item.slug}
        map={(row) => mapOfItem(row, mode)}
        details={({ item }) => linkTo("items", item.slug)}
        short={({ item, from, on, spots }) => ({
          picture: <ItemTile name={item.name} kind={item.kind} />,
          name: item.name,
          about: on[0] ? `Best map: ${on[0].map.name}` : from.length > 0 ? `From ${some([...new Set(from.map(({ row }) => row.foe.name))], 1)}` : DROP_KINDS[dropKind(item)].one,
          number: spots > 0 ? amount(spots) : undefined,
        })}
        foot="A click on an item opens the map with everybody who drops it."
        empty="No item is like that. Take a filter away."
      />
    </ListPage>
  );
}
