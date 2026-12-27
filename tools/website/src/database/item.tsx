// The page of one item: /items/plague-idol

import { useEffect, useMemo, useState } from "preact/hooks";
import { linkTo } from "../site/now";
import { isThere } from "../site/pages";
import { ClassTile, ItemTile, Sign } from "../site/ui";
import { amount, count } from "../site/words";
import { askItem, type AboutItem } from "../site/wiki";
import { DetailPage, Facts, Line, MainButton, Minis, Nobody, OnlyIn, Pane, Some } from "./details";
import type { Chosen } from "./frame";
import { mapOfItem, takersOf, useItems, type ItemFiles } from "./items";
import { dropKind, namesOf, npcRows, spotsIn } from "./model";
import { NpcTile } from "./npcs";
import { DROP_KINDS, listed, several, some } from "./words";

/** What the wiki says about it, as soon as it is there. */
function useAbout(name: string | undefined): AboutItem | null {
  const [about, setAbout] = useState<AboutItem | null>(null);
  useEffect(() => {
    let isGone = false;
    setAbout(null);
    if (name) void askItem(name).then((it) => isGone || setAbout(it));
    return () => {
      isGone = true;
    };
  }, [name]);
  return about;
}

export function ItemPage({ files, chosen, slug }: { files: ItemFiles; chosen: Chosen; slug: string }) {
  const { mode } = chosen;
  const { maps, rows, npcs } = useItems(files, mode);
  const row = rows.find(({ item }) => item.slug === slug);
  const about = useAbout(row?.item.name);
  const givers = useMemo(() => {
    const own = files.npcs.npcs.filter((npc) => npc.wares.some((it) => it.kind !== "skill" && it.name === row?.item.name));
    return npcRows(own, files.npcs.places, maps);
  }, [row?.item]);
  if (!row) return <Nobody tool="items" list="items" />;

  const { item, from, on, spots } = row;
  const isDropped = from.length > 0;
  const takers = takersOf(item, npcs);
  const kind = DROP_KINDS[dropKind(item)].one;
  const armies = [...Map.groupBy(from, (it) => it.row.foe.armies[0] ?? "")].filter(([name]) => name !== "").sort((a, b) => b[1].length - a[1].length);
  const droppers = armies[0] && armies[0][1].length > from.length / 2 ? `Mostly the ${armies[0][0]} drop it.` : from.length > 0 ? `${count(from.length, "kind")} of foes ${from.length === 1 ? "drops" : "drop"} it.` : givers.length > 0 ? `${count(givers.length, "NPC")} ${givers.length === 1 ? "has" : "have"} it.` : "";
  const seen = from.filter((it) => it.row.spots > 0);
  const unseen = from.filter((it) => it.row.spots === 0);
  const amounts = new Set(takers.flatMap(({ wares }) => wares.flatMap((it) => it.costs.filter(([name]) => name === item.name).map(([, amount]) => amount))));
  const things = takers.reduce((sum, { wares }) => sum + wares.length, 0);
  const all = mapOfItem(row, mode);
  const [best] = on;
  const minis = on.map(({ map, count }) => ({ map, count, points: from.flatMap(({ row }) => spotsIn(row.foe, mode).filter(([id]) => id === map.id).map(([, , , x, y]) => [x, y] as const)) }));
  const forIt = (
    <Pane title="What you get for it" more={takers.length > 0 ? `${count(things, "thing")}${amounts.size === 1 ? `, for ${several([...amounts][0]!, item.name)} each` : ""}` : undefined}>
      {takers.length > 0 ? (
        <ul class="links">
          {takers.map(({ npc, wares }) => (
            <Line
              key={npc.slug}
              href={linkTo("npcs", npc.slug)}
              picture={<NpcTile npc={npc} />}
              name={npc.name}
              about={
                <>
                  {npcRows([npc], files.npcs.places, maps)[0]!.names[0]}
                  <br />
                  {some([...new Set(wares.map((it) => it.name))], 3)}
                </>
              }
            />
          ))}
        </ul>
      ) : (
        <p class="empty">No collector takes it.</p>
      )}
    </Pane>
  );
  const having = (
    <Pane kind="wide" title="Who has it" more={count(givers.length, "NPC")}>
      <ul class="links">
        <Some all={givers} most={isDropped ? 8 : 40} what="NPCs">
          {({ npc, names }) => {
            const ware = npc.wares.find((it) => it.name === item.name)!;
            const costs = [...(ware.gold ? [`${amount(ware.gold)} gold`] : []), ...ware.costs.map(([name, count]) => several(count, name))];
            return <Line key={npc.slug} href={linkTo("npcs", npc.slug)} picture={<NpcTile npc={npc} />} name={npc.name} about={[some(names, 1), costs.length > 0 ? `for ${listed(costs)}` : ""].filter(Boolean).join(", ")} />;
          }}
        </Some>
      </ul>
    </Pane>
  );
  return (
    <DetailPage
      tool="items"
      list="Items"
      name={item.name}
      picture={<ItemTile name={item.name} kind={item.kind} />}
      about={`${kind}. ${about?.words || droppers}`}
      source={item.source}
      buttons={
        <>
          {all && <MainButton href={all}>Show on the map</MainButton>}
          {best && isThere("farm-finder") && (
            <a class="button" href={linkTo("farm-finder", null, { item: item.slug, mode })}>
              <Sign of="route" size={15} />
              Plan a farm
            </a>
          )}
        </>
      }
    >
      <div class="column">
        {about && about.facts.length > 0 && (
          <Pane title="About it">
            <Facts all={about.facts} />
          </Pane>
        )}
        <Pane
          title="Who drops it"
          more={from.length > 0 ? count(from.length, "kind of foe", "kinds of foes") : undefined}
          foot={
            seen.length > 0 && unseen.length > 0
              ? `${count(unseen.length, "more kind")} ${unseen.length === 1 ? "stands" : "stand"} on maps that we haven't recorded${mode === "hard" ? "" : " in normal mode"}.`
              : undefined
          }
        >
          {isDropped ? (
            <ul class="links">
              <Some all={[...seen, ...unseen]} most={Math.max(12, seen.length)} what="kinds">
                {({ row: { foe, on, spots }, onlyIf }) => (
                  <Line
                    key={foe.slug}
                    href={linkTo("foes", foe.slug)}
                    picture={<ClassTile of={foe.profession} />}
                    name={foe.name}
                    about={onlyIf ? `Only ${onlyIf}` : on.length === 1 ? on[0]!.map.name : on.length > 1 ? `${on.length} maps` : some(namesOf(foe.places.map((at) => files.foes.places[at]!.name)), 1)}
                    right={spots > 0 ? amount(spots) : undefined}
                  />
                )}
              </Some>
            </ul>
          ) : (
            <p class="empty">By the wiki, no foe drops it.</p>
          )}
        </Pane>
        {!isDropped && forIt}
      </div>
      {isDropped ? (
        <Pane
          kind="wide"
          title="Where"
          more={spots > 0 ? `${count(spots, "foe")} on ${count(on.length, "recorded map")}, ${mode} mode` : undefined}
          foot={
            best && (
              <>
                <Sign of="coins" size={16} />
                <span>
                  <b>{`Best map: ${best.map.name}.`}</b>
                  {` ${count(best.count, "foe")} there can drop it.`}
                </span>
                {isThere("vanquish-guide") && <a href={linkTo("vanquish-guide", best.map.slug, { mode })}>Vanquish guide</a>}
              </>
            )
          }
        >
          {minis.length > 0 ? (
            <Minis all={minis} href={(map) => linkTo("map-viewer", null, { drops: item.slug, map: map.slug, mode })} />
          ) : (
            <OnlyIn chosen={chosen} isThere={from.some((it) => it.row.foe.spots.length > 0)}>
              {`None of them was recorded in ${mode} mode yet. By the wiki they are on ${some(namesOf(from.flatMap(({ row }) => row.foe.places.map((at) => files.foes.places[at]!.name))), 12) || "a map that it does not name"}.`}
            </OnlyIn>
          )}
        </Pane>
      ) : (
        givers.length > 0 && having
      )}
      {isDropped && (
        <div class="column">
          {forIt}
          {givers.length > 0 && having}
        </div>
      )}
    </DetailPage>
  );
}
