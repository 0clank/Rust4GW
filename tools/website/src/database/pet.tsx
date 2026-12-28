// The page of one pet: /pets/white-tiger

import { useMemo } from "react";
import type { MapOf } from "../site/data";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { capital, count } from "../site/words";
import { DetailPage, Facts, Line, MainButton, Minis, Nobody, Pane, type OnGround } from "./details";
import { fightsLike, npcRows, petRows, range } from "./model";
import { mapOfNpc, NpcTile } from "./npcs";
import { mapOfPet, PetTile, type PetFiles } from "./pets";
import { damageOf, one, seconds, some } from "./words";

/** Of a pet at level 20 without an evolution: https://wiki.guildwars.com/wiki/Animal_companion */
const HEALTH = 480;
const ARMOR = 80;

export function PetPage({ files, slug }: { files: PetFiles; slug: string }) {
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const { pets, places, evolutions } = files.pets;
  const pet = pets.find((it) => it.slug === slug);
  const row = useMemo(() => pet && petRows([pet], places, maps)[0], [pet]);
  const tamers = useMemo(() => npcRows(files.npcs.npcs.filter((it) => it.kind === "pets"), files.npcs.places, maps), []);
  if (!pet || !row) return <Nobody tool="pets" list="pets" />;

  const usual = Math.min(...row.levels);
  const minis: OnGround[] = row.on.map(({ map, count }) => {
    const here = pet.spots.filter(([id]) => id === map.id);
    const at = (isOld: boolean) => here.filter(([, level]) => level > usual === isOld).map(([, , x, y]) => [x, y] as const);
    return { map, count, points: at(false), gold: at(true) };
  });
  const missing = row.names.filter((name) => !row.on.some(({ map }) => map.name === name));
  const older = pet.places.filter(([, level]) => level > usual).map(([at, level]) => `level ${level} in ${places[at]!.name}`);
  const others = pets.filter((it) => it !== pet && fightsLike(it, pet)).length;
  const strongest = Math.max(...evolutions.map(({ damage }) => damage[1]));
  const regions = [...row.where.regions];
  const all = mapOfPet(row);
  const spots = pet.spots.length;
  const byNear = [...tamers].sort((a, b) => Number(row.on.some(({ map }) => b.names.includes(map.name))) - Number(row.on.some(({ map }) => a.names.includes(map.name))) || b.on.length - a.on.length);
  return (
    <DetailPage
      tool="pets"
      list="Pets"
      name={pet.name}
      picture={<PetTile pet={pet} />}
      about={`${capital(pet.family)}${regions.length > 0 ? ` from ${some(regions, 2)}` : ""}. Level ${range(row.levels)}.`}
      source={pet.source}
      buttons={
        <>
          {all && <MainButton href={all}>{spots > 0 ? `Show its ${count(spots, "place")}` : "Show on the map"}</MainButton>}
          <a className="button" href={linkTo("build-editor", null, { pet: pet.slug })}>
            <Sign of="team" size={15} />
            Give it to my team
          </a>
        </>
      }
    >
      <div className="column">
        <Pane title="In a fight" more="at level 20">
          <Facts
            all={[
              ["Damage", damageOf(pet)],
              ["Attacks every", seconds(pet.attackTime)],
              ...(pet.fourthAttack ? [["Each fourth attack", pet.fourthAttack] as [string, string]] : []),
              ["Armor", String(ARMOR)],
              ["Faster than you", pet.fasterMove > 0 ? `${pet.fasterMove}%` : "no"],
            ]}
          />
        </Pane>
        <Pane title="What it can become" more="at level 20" foot={others > 0 ? `${count(others, "other pet")} ${others === 1 ? "fights" : "fight"} exactly like it. Choose the one you like best.` : "No other pet fights like it."}>
          <table className="evolutions">
            <thead>
              <tr>
                <th>Kind</th>
                <th className="number">Health</th>
                <th className="number">Damage</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {[...evolutions]
                .sort((a, b) => b.health - a.health)
                .map(({ name, health, damage }) => (
                  <tr key={name}>
                    <td>
                      <b>{name}</b>
                    </td>
                    <td className="number">{HEALTH + health}</td>
                    <td className="number">{`${damage[0]} to ${damage[1]}`}</td>
                    <td>
                      <span className="bar" style={{ "--part": `${(damage[1] / strongest) * 100}%` }} />
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
          <p className="quiet words">Damage with 12 ranks of Beast Mastery. How it fights while it grows decides what it becomes.</p>
        </Pane>
      </div>
      <Pane
        kind="wide"
        title="Where it is"
        more={spots > 0 ? `${count(spots, "place")} on ${count(row.on.length, "recorded map")}` : undefined}
        foot={older.length > 0 ? <span className="with-dot">{`There is an older one: ${some([...new Set(older)], 3)}`}</span> : undefined}
      >
        {minis.length > 0 ? (
          <Minis all={minis} href={(map: MapOf) => linkTo("map-viewer", null, { pet: pet.slug, map: map.slug })} missing={missing} />
        ) : (
          <div className="empty">
            <p>Nobody has recorded it yet. By the wiki it is here:</p>
            <ul className="names">
              {missing.map((it) => (
                <li key={it}>{it}</li>
              ))}
            </ul>
          </div>
        )}
      </Pane>
      <div className="column">
        <Pane title="How to get it">
          <ol className="steps">
            <li>If you have a pet, leave it at a pet tamer.</li>
            <li>Take the skill Charm Animal with you.</li>
            <li>{`Go to ${one(pet.name.toLowerCase())} and use the skill on it.`}</li>
          </ol>
        </Pane>
        <Pane title="Pet tamers" more={String(tamers.length)}>
          <ul className="links">
            {byNear.map((it) => (
              <Line key={it.npc.slug} href={mapOfNpc(it) ?? linkTo("npcs", it.npc.slug)} picture={<NpcTile npc={it.npc} />} name={it.npc.name} about={some(it.names, 2)} />
            ))}
          </ul>
        </Pane>
      </div>
    </DetailPage>
  );
}
