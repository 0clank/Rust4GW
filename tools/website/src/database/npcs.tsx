// The list of all NPCs: /npcs

import { useMemo } from "react";
import { slugOf, type Files, type NpcOf, type SkillOf } from "../site/data";
import { linkTo } from "../site/now";
import { ItemTile, Sign } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { Check, Choice, Classes, Lines, List, ListPage, Part, Toggles, usePlaces, type Chip, type Chosen, type Column, type Option } from "./frame";
import { ALL_TRADES, ATTRIBUTES, HELP, isWantedNpc, npcRows, TRADES, type Got, type NpcRow, type WantedNpc } from "./model";
import { gives, GOT, kindOf, NPC_KINDS, several, some, takes } from "./words";

export type NpcFiles = Pick<Files, "maps" | "npcs" | "items" | "foes">;

const byName = (a: NpcRow, b: NpcRow) => a.npc.name.localeCompare(b.npc.name);

/** The map viewer at its place. */
export const mapOfNpc = ({ npc, where, on }: NpcRow, map: string | null = null) =>
  where.maps.size > 0 ? linkTo("map-viewer", null, { npc: npc.slug, map: on.find((it) => it.map.slug === map)?.map.slug ?? on[0]?.map.slug }) : null;

export function NpcTile({ npc }: { npc: Pick<NpcOf, "kind"> }) {
  return (
    <span className={`npc-tile is-${npc.kind}`}>
      <Sign of={kindOf(npc).sign} />
    </span>
  );
}

export function NpcsPage({ files, chosen }: { files: NpcFiles; chosen: Chosen }) {
  const { address, set } = chosen;
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const rows = useMemo(() => npcRows(files.npcs.npcs, files.npcs.places, maps), []);
  const byPlace = usePlaces(chosen, files.maps.maps);
  const items = useMemo(() => new Map(files.items.items.map((it) => [it.name, it])), []);
  const byKind = useMemo(() => Map.groupBy(rows, ({ npc }) => npc.kind), []);
  const quests = useMemo(() => rows.filter(({ npc }) => npc.quests.some(([, gives]) => gives)).length, []);
  const taken = useMemo(() => [...new Set(rows.flatMap(({ npc }) => npc.wares.flatMap((it) => (it.kind === "collector" ? it.costs.map(([item]) => item) : []))))].sort((a, b) => a.localeCompare(b)), []);

  const trades = address.get("trades");
  const kind = trades === "all" ? ALL_TRADES : trades !== null && trades in NPC_KINDS ? trades : null;
  const item = taken.find((it) => slugOf(it) === address.get("takes")) ?? null;
  const given = address.get("gives");
  const got = given !== null && given in GOT ? (given as Exclude<Got, "other">) : null;
  const wanted: WantedNpc = {
    ...byPlace.wanted,
    text: chosen.text,
    kind,
    givesQuests: address.has("quests"),
    takes: item,
    gives: got,
    profession: address.get("class"),
    isRecorded: address.has("recorded"),
  };
  const found = useMemo(() => rows.filter((it) => isWantedNpc(it, wanted, ATTRIBUTES)), [JSON.stringify(wanted)]);

  const chips: Chip[] = [
    ...(kind ? [{ name: kind === ALL_TRADES ? "Everybody who trades" : NPC_KINDS[kind]!.many, clear: { trades: null } }] : []),
    ...(wanted.givesQuests ? [{ name: "Gives quests", clear: { quests: null } }] : []),
    ...byPlace.chips,
    ...(item ? [{ name: `Takes ${item}`, clear: { takes: null } }] : []),
    ...(got ? [{ name: `Gives: ${GOT[got]}`, clear: { gives: null } }] : []),
    ...(wanted.profession ? [{ name: `For ${capital(wanted.profession)}`, clear: { class: null } }] : []),
    ...(wanted.isRecorded ? [{ name: "On recorded maps", clear: { recorded: null } }] : []),
  ];

  const columns: Column<NpcRow>[] = [
    {
      key: "name",
      name: "NPC",
      order: byName,
      cell: ({ npc }) => (
        <span className="named">
          <NpcTile npc={npc} />
          <b>{npc.name}</b>
        </span>
      ),
    },
    { key: "kind", name: "Kind", order: (a, b) => kindOf(a.npc).one.localeCompare(kindOf(b.npc).one) || byName(a, b), cell: ({ npc }) => kindOf(npc).one || <span className="quiet">{npc.quests.some(([, gives]) => gives) ? "Gives quests" : ""}</span> },
    {
      key: "takes",
      name: "Takes",
      cell: ({ npc, takes: item }) =>
        item ? (
          <span className="named">
            <ItemTile name={item[0]} kind={items.get(item[0])?.kind} />
            {several(item[1], item[0])}
          </span>
        ) : (
          takes(npc)
        ),
    },
    { key: "gives", name: "Gives", cell: ({ npc }) => gives(npc) },
    { key: "map", name: "Map", order: (a, b) => (a.names[0] ?? "~").localeCompare(b.names[0] ?? "~") || byName(a, b), cell: ({ names }) => some(names, 1) },
  ];

  const lines = (kinds: readonly string[]): Option[] => kinds.map((it) => ({ value: it, name: NPC_KINDS[it]!.many, count: byKind.get(it)?.length ?? 0 }));
  const shown = wanted.givesQuests ? "quests" : trades === "all" ? "all" : kind;
  const choose = (value: string | null) => set(value === "quests" ? { trades: null, quests: "1" } : { trades: value === shown ? null : value, quests: null });
  return (
    <ListPage
      title="NPCs"
      hint="Name, or what you want to buy"
      chosen={chosen}
      chips={chips}
      counted={found.length === rows.length ? count(rows.length, "NPC") : `${amount(found.length)} of ${count(rows.length, "NPC")}`}
      show={`Show ${count(found.length, "NPC")}`}
      filters={
        <>
          <Part name="Trades">
            <Lines
              options={[
                { value: null, name: "Everybody", count: rows.length },
                { value: "all", name: "Everybody who trades", count: TRADES.reduce((sum, it) => sum + (byKind.get(it)?.length ?? 0), 0) },
                ...lines(TRADES),
              ]}
              value={shown}
              choose={choose}
            />
          </Part>
          <Part name="Other help">
            <Lines options={[...lines(HELP), { value: "quests", name: "Gives quests", count: quests }]} value={shown} choose={choose} />
          </Part>
          <Part name="Where">
            {byPlace.choices}
            {byPlace.mine}
          </Part>
          <Part name="Takes">
            <Choice label="Takes" options={[{ value: null, name: "Any item" }, ...taken.map((it) => ({ value: slugOf(it), name: it }))]} value={item && slugOf(item)} choose={(value) => set({ takes: value })} />
          </Part>
          <Part name="Gives">
            <Toggles options={Object.entries(GOT).map(([value, name]) => ({ value, name }))} value={got} choose={(value) => set({ gives: value })} />
          </Part>
          <Part name="For class">
            <Classes value={wanted.profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Only">
            <Check name="On recorded maps" is={wanted.isRecorded} set={(is) => set({ recorded: is ? "1" : null })} />
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="name"
        chosen={chosen}
        keyOf={({ npc }) => npc.slug}
        map={(row) => mapOfNpc(row, address.get("map"))}
        details={({ npc }) => linkTo("npcs", npc.slug)}
        short={({ npc, names, takes: item }) => ({
          picture: <NpcTile npc={npc} />,
          name: npc.name,
          about: [kindOf(npc).one, item ? `takes ${several(item[1], item[0])}` : "", some(names, 1)].filter(Boolean).join(", "),
        })}
        foot="A click on an NPC opens the map viewer at its place."
        empty="No NPC is like that. Take a filter away."
      />
    </ListPage>
  );
}

/** Skills by their names, for what a trainer has. */
export const skillsByName = (skills: readonly SkillOf[]): ReadonlyMap<string, SkillOf> => new Map(skills.map((it) => [it.name, it]));
