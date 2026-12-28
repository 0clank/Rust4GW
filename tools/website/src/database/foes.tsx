// The list of all foes: /foes. With `elite` in the address it is about the elite skills that bosses have: elites.tsx.

import { useMemo, type ReactNode } from "react";
import { slugOf, type Files, type FoeOf, type ItemOf, type MapOf } from "../site/data";
import { linkTo, readOpen } from "../site/now";
import { ClassTile, ItemTile, SkillTile } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { ElitesPage, type EliteChoice } from "./elites";
import { Check, Choice, Classes, Levels, List, ListPage, ModePart, modeChip, Part, readLevels, Toggles, usePlaces, Lines, type Chip, type Chosen, type Column, type Option } from "./frame";
import { canCapture, dropsOf, foeRows, isWantedFoe, namesOf, range, type DropKind, type FoeRow, type WantedFoe } from "./model";
import { some, whereWords } from "./words";

const byName = (a: FoeRow, b: FoeRow) => a.foe.name.localeCompare(b.foe.name);
const HIGHEST = 30;
const MOST_ITEMS = 5;
/** Those with the most kinds of foes. */
const COMMON = ["Human", "Demon", "Plant", "Charr", "Insect"];

export function Drops({ foe, items }: { foe: FoeOf; items: ReadonlyMap<string, ItemOf> }) {
  const all = dropsOf(foe, items);
  return (
    <span className="tiles">
      {all.slice(0, MOST_ITEMS).map(({ name, item }) => {
        const tile = <ItemTile name={name} kind={item?.kind} />;
        return item ? (
          <a key={name} href={linkTo("items", item.slug)} title={name} aria-label={name}>
            {tile}
          </a>
        ) : (
          <span key={name} title={name}>{tile}</span>
        );
      })}
      {all.length > MOST_ITEMS && <small>{`+${all.length - MOST_ITEMS}`}</small>}
    </span>
  );
}

/** Whether the map viewer has something to show of it. */
export const isOnMaps = ({ where }: FoeRow) => where.maps.size > 0;
export const mapOfFoe = (row: FoeRow, mode: string) => (isOnMaps(row) ? linkTo("map-viewer", null, { foe: row.foe.slug, mode }) : null);

/** Where it is, also if it was never recorded. */
export function whereOfFoe({ on, where, foe }: FoeRow, places: Files["foes"]["places"]): [string, string] {
  if (on.length > 0) return whereWords(on);
  const names = namesOf(foe.places.map((at) => places[at]!.name));
  return names.length > 0 ? ["", some(names, 1)] : where.maps.size > 0 ? ["", count(where.maps.size, "map")] : ["", ""];
}

const DROPS: { value: DropKind; name: string }[] = [
  { value: "unique", name: "Unique item" },
  { value: "collector", name: "For collectors" },
  { value: "material", name: "Material" },
];

export type FoeFiles = Pick<Files, "maps" | "foes" | "items" | "start">;

export function FoesPage({ files, chosen }: { files: FoeFiles; chosen: Chosen }) {
  const { address, set, mode } = chosen;
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const rows = useMemo(() => foeRows(files.foes, maps, mode), [mode]);
  const bosses = useMemo(() => rows.filter((it) => it.foe.boss).length, [rows]);
  const captured = useMemo(() => rows.filter(canCapture).length, [rows]);

  const show = (
    <Part name="Show">
      <Lines
        options={[
          { value: null, name: "All kinds", count: rows.length },
          { value: "bosses", name: "Bosses", count: bosses },
          { value: "elites", name: "Elite to capture", count: captured },
        ]}
        value={address.has("elite") ? "elites" : address.get("show") === "bosses" ? "bosses" : null}
        choose={(value) =>
          value === "elites"
            ? set({ show: null, elite: (readOpen() ? "my-team" : "all") satisfies EliteChoice, creature: null, level: null, drops: null, recorded: null, sort: null })
            : set({ show: value, elite: null, when: null, continent: null, sort: null })
        }
      />
    </Part>
  );
  return address.has("elite") ? (
    <ElitesPage files={files} rows={rows} maps={maps} chosen={chosen} show={show} />
  ) : (
    <AllFoes files={files} rows={rows} maps={files.maps.maps} chosen={chosen} show={show} />
  );
}

function AllFoes({ files, rows, maps, chosen, show }: { files: FoeFiles; rows: FoeRow[]; maps: MapOf[]; chosen: Chosen; show: ReactNode }) {
  const { address, set, mode } = chosen;
  const { skills, places, foes } = files.foes;
  const items = useMemo(() => new Map(files.items.items.map((it) => [it.name, it])), []);
  const creatures = useMemo(() => {
    const all = new Map<string, number>();
    for (const { creature } of foes) if (creature) all.set(creature, (all.get(creature) ?? 0) + 1);
    return [...all].sort(([a], [b]) => a.localeCompare(b));
  }, []);
  const byPlace = usePlaces(chosen, maps);

  const creature = creatures.find(([name]) => slugOf(name) === address.get("creature"))?.[0] ?? null;
  const skill = skills.find((it) => slugOf(it.name) === address.get("skill")) ?? null;
  const levels = readLevels(address.get("level"));
  const drops = DROPS.find((it) => it.value === address.get("drops")) ?? null;
  const wanted: WantedFoe = {
    ...byPlace.wanted,
    text: chosen.text,
    isBoss: address.get("show") === "bosses",
    profession: address.get("class"),
    creature,
    levels,
    drops: drops?.value ?? null,
    isRecorded: address.has("recorded"),
    skill: skill && slugOf(skill.name),
  };
  const found = useMemo(() => rows.filter((it) => isWantedFoe(it, wanted, items, skills, places)), [rows, JSON.stringify(wanted)]);

  const chips: Chip[] = [
    ...(wanted.isBoss ? [{ name: "Bosses", clear: { show: null } }] : []),
    ...(wanted.profession ? [{ name: capital(wanted.profession), clear: { class: null } }] : []),
    ...(creature ? [{ name: creature, clear: { creature: null } }] : []),
    ...(skill ? [{ name: `With ${skill.name}`, clear: { skill: null } }] : []),
    ...byPlace.chips,
    ...(levels ? [{ name: `Level ${range([...new Set(levels)])}`, clear: { level: null } }] : []),
    ...(drops ? [{ name: drops.name, clear: { drops: null } }] : []),
    ...(wanted.isRecorded ? [{ name: "On recorded maps", clear: { recorded: null } }] : []),
    ...modeChip(chosen),
  ];

  const columns: Column<FoeRow>[] = [
    {
      key: "name",
      name: "Foe",
      order: byName,
      cell: ({ foe }) => (
        <span className="named">
          <ClassTile of={foe.profession} />
          <b>{foe.name}</b>
        </span>
      ),
    },
    { key: "level", name: "Level", isNumber: true, order: (a, b) => (b.levels.at(-1) ?? 0) - (a.levels.at(-1) ?? 0) || byName(a, b), cell: ({ levels }) => range(levels) },
    {
      key: "elite",
      name: "Elite",
      order: (a, b) => Number(b.elites.length > 0) - Number(a.elites.length > 0) || (a.elites[0]?.name ?? "").localeCompare(b.elites[0]?.name ?? "") || byName(a, b),
      cell: ({ elites: [first] }) =>
        first && (
          <span className="named">
            <SkillTile {...first} />
            {first.name}
          </span>
        ),
    },
    { key: "places", name: "Places", isNumber: true, order: (a, b) => b.spots - a.spots || b.where.maps.size - a.where.maps.size || byName(a, b), cell: ({ spots }) => (spots > 0 ? amount(spots) : "") },
    {
      key: "where",
      name: "Where",
      cell: (row) => {
        const [words, more] = whereOfFoe(row, places);
        return (
          <>
            {words}
            <span className="quiet">{more}</span>
          </>
        );
      },
    },
    { key: "drops", name: "Drops", order: (a, b) => b.foe.drops.length - a.foe.drops.length || byName(a, b), cell: ({ foe }) => <Drops foe={foe} items={items} /> },
  ];

  const kinds: Option[] = [{ value: null, name: `All ${creatures.length} kinds` }, ...creatures.map(([name, count]) => ({ value: slugOf(name), name: `${name} (${count})` }))];
  return (
    <ListPage
      title="Foes"
      hint="Foe, skill, item or map"
      chosen={chosen}
      chips={chips}
      counted={found.length === rows.length ? count(rows.length, "kind") : `${amount(found.length)} of ${count(rows.length, "kind")}`}
      show={`Show ${count(found.length, "foe")}`}
      filters={
        <>
          {show}
          <Part name="Class">
            <Classes value={wanted.profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Creature">
            <Choice label="Creature" options={kinds} value={creature && slugOf(creature)} choose={(value) => set({ creature: value })} />
            <Toggles options={COMMON.map((it) => ({ value: slugOf(it), name: it }))} value={creature && slugOf(creature)} choose={(value) => set({ creature: value })} />
          </Part>
          <Part name="Where">{byPlace.choices}</Part>
          <Part name="Level">
            <Levels least={0} most={HIGHEST} value={levels} choose={(value) => set({ level: value })} />
          </Part>
          <ModePart chosen={chosen} />
          <Part name="Drops">
            <Toggles options={DROPS} value={wanted.drops} choose={(value) => set({ drops: value })} />
          </Part>
          <Part name="Only">
            <Check name="On recorded maps" is={wanted.isRecorded} set={(is) => set({ recorded: is ? "1" : null })} />
            {byPlace.mine}
          </Part>
          <Part name="With a skill">
            <Choice
              label="Skill"
              options={[{ value: null, name: "Any skill" }, ...[...new Set(skills.map((it) => it.name))].sort((a, b) => a.localeCompare(b)).map((name) => ({ value: slugOf(name), name }))]}
              value={wanted.skill}
              choose={(value) => set({ skill: value })}
            />
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="places"
        chosen={chosen}
        keyOf={({ foe }) => foe.slug}
        map={(row) => mapOfFoe(row, mode)}
        details={({ foe }) => linkTo("foes", foe.slug)}
        short={(row) => ({
          picture: <ClassTile of={row.foe.profession} />,
          name: row.foe.name,
          about: [row.levels.length > 0 ? `Level ${range(row.levels)}` : "", whereOfFoe(row, places).join(""), row.elites[0]?.name].filter(Boolean).join(", "),
          number: row.spots > 0 ? amount(row.spots) : undefined,
        })}
        foot="A click on a foe opens the map with all its places."
        empty="No foe is like that. Take a filter away."
      />
    </ListPage>
  );
}
