// The list of all pets: /pets

import { useMemo } from "react";
import { slugOf, type Files } from "../site/data";
import { linkTo } from "../site/now";
import { Portrait } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { Check, Levels, Lines, List, ListPage, Part, readLevels, Toggles, usePlaces, type Chip, type Chosen, type Column } from "./frame";
import { isWantedPet, petRows, range, USUAL_ATTACK, type PetRow, type WantedPet } from "./model";
import { damageOf, seconds, some } from "./words";

export type PetFiles = Pick<Files, "maps" | "pets" | "npcs">;

const byName = (a: PetRow, b: PetRow) => a.pet.name.localeCompare(b.pet.name);
const HIGHEST = 20;

/** The map viewer with all its places. */
export const mapOfPet = ({ pet, where }: PetRow) => (where.maps.size > 0 ? linkTo("map-viewer", null, { pet: pet.slug }) : null);

export function PetTile({ pet }: { pet: PetRow["pet"] }) {
  return (
    <span className={`pet-tile is-${slugOf(pet.family)}`}>
      <Portrait file={pet.picture} sign="paw" />
    </span>
  );
}

export function PetsPage({ files, chosen }: { files: PetFiles; chosen: Chosen }) {
  const { address, set } = chosen;
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const rows = useMemo(() => petRows(files.pets.pets, files.pets.places, maps), []);
  const byPlace = usePlaces(chosen, files.maps.maps);
  const counted = (of: (row: PetRow) => string) => [...Map.groupBy(rows, of)].map(([name, all]) => ({ value: slugOf(name), name: capital(name), count: all.length }));
  const families = useMemo(() => counted(({ pet }) => pet.family).sort((a, b) => a.name.localeCompare(b.name)), []);
  const damages = useMemo(() => counted(({ pet }) => pet.damage).sort((a, b) => b.count - a.count), []);

  const family = families.find((it) => it.value === address.get("type")) ?? null;
  const damage = damages.find((it) => it.value === address.get("damage")) ?? null;
  const levels = readLevels(address.get("level"));
  const speed = address.get("attacks");
  const wanted: WantedPet = {
    ...byPlace.wanted,
    text: chosen.text,
    family: rows.find(({ pet }) => slugOf(pet.family) === family?.value)?.pet.family ?? null,
    damage: rows.find(({ pet }) => slugOf(pet.damage) === damage?.value)?.pet.damage ?? null,
    isFast: speed === "faster",
    levels,
    isRecorded: address.has("recorded"),
  };
  const found = rows.filter((it) => isWantedPet(it, wanted));

  const chips: Chip[] = [
    ...(family ? [{ name: family.name, clear: { type: null } }] : []),
    ...(damage ? [{ name: `${damage.name} damage`, clear: { damage: null } }] : []),
    ...(wanted.isFast ? [{ name: "Attacks faster", clear: { attacks: null } }] : []),
    ...byPlace.chips,
    ...(levels ? [{ name: `Level ${range([...new Set(levels)])}`, clear: { level: null } }] : []),
    ...(wanted.isRecorded ? [{ name: "On recorded maps", clear: { recorded: null } }] : []),
  ];

  const columns: Column<PetRow>[] = [
    {
      key: "name",
      name: "Pet",
      order: byName,
      cell: ({ pet }) => (
        <span className="named">
          <PetTile pet={pet} />
          <b>{pet.name}</b>
        </span>
      ),
    },
    { key: "type", name: "Type", order: (a, b) => a.pet.family.localeCompare(b.pet.family) || byName(a, b), cell: ({ pet }) => capital(pet.family) },
    { key: "damage", name: "Damage", order: (a, b) => a.pet.damage.localeCompare(b.pet.damage) || byName(a, b), cell: ({ pet }) => <span title={capital(damageOf(pet))}>{capital(pet.damage)}</span> },
    {
      key: "attacks",
      name: "Attacks every",
      isNumber: true,
      order: (a, b) => a.pet.attackTime - b.pet.attackTime || byName(a, b),
      cell: ({ pet }) => <span className={pet.attackTime < USUAL_ATTACK ? "fair" : undefined}>{seconds(pet.attackTime)}</span>,
    },
    { key: "level", name: "Level", isNumber: true, order: (a, b) => (b.levels.at(-1) ?? 0) - (a.levels.at(-1) ?? 0) || byName(a, b), cell: ({ levels }) => range(levels) },
    {
      key: "where",
      name: "Found on",
      order: (a, b) => b.names.length - a.names.length || byName(a, b),
      cell: ({ names, where }) => (
        <>
          {names.length === 1 ? names[0] : count(names.length, "map")}
          <span className="quiet">{where.regions.size > 0 ? `, ${some([...where.regions], 2)}` : ""}</span>
        </>
      ),
    },
    { key: "places", name: "Places", isNumber: true, order: (a, b) => b.pet.spots.length - a.pet.spots.length || b.names.length - a.names.length || byName(a, b), cell: ({ pet }) => (pet.spots.length > 0 ? amount(pet.spots.length) : "") },
  ];

  return (
    <ListPage
      title="Pets"
      hint="Name of a pet, or a map"
      chosen={chosen}
      chips={chips}
      counted={found.length === rows.length ? count(rows.length, "pet") : `${found.length} of ${count(rows.length, "pet")}`}
      show={`Show ${count(found.length, "pet")}`}
      note="The type is ours. The wiki doesn't sort them."
      filters={
        <>
          <Part name="Type">
            <Lines options={[{ value: null, name: "All", count: rows.length }, ...families]} value={family?.value ?? null} choose={(value) => set({ type: value })} />
          </Part>
          <Part name="Damage">
            <Lines options={[{ value: null, name: "Any", count: rows.length }, ...damages]} value={damage?.value ?? null} choose={(value) => set({ damage: value })} />
          </Part>
          <Part name="Attacks">
            <Toggles options={[{ value: "faster", name: "Faster than every 2 s" }]} value={speed} choose={(value) => set({ attacks: value })} />
          </Part>
          <Part name="Where">{byPlace.choices}</Part>
          <Part name="Level when you find it">
            <Levels least={1} most={HIGHEST} value={levels} choose={(value) => set({ level: value })} />
          </Part>
          <Part name="Only">
            <Check name="On recorded maps" is={wanted.isRecorded} set={(is) => set({ recorded: is ? "1" : null })} />
            {byPlace.mine}
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="places"
        chosen={chosen}
        keyOf={({ pet }) => pet.slug}
        map={mapOfPet}
        details={({ pet }) => linkTo("pets", pet.slug)}
        short={({ pet, names, levels }) => ({
          picture: <PetTile pet={pet} />,
          name: pet.name,
          about: `${capital(pet.family)}, level ${range(levels)}, ${some(names, 1)}`,
          number: pet.spots.length > 0 ? amount(pet.spots.length) : undefined,
        })}
        foot="A click on a pet opens the map with all its places."
        empty="No pet is like that. Take a filter away."
      />
    </ListPage>
  );
}
