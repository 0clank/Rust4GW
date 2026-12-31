// The page of one NPC: /npcs/kegai

import { useMemo, useState } from "react";
import { Board, type Point } from "../site/board";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap, useNow } from "../site/now";
import { ItemTile, Portrait, Sign, SkillTile } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { DetailPage, Line, MainButton, Nobody, Pane, Some, useOutline } from "./details";
import type { Chosen } from "./frame";
import { foeRows, gotOf, npcRows, onMaps, spotsIn, TRADES } from "./model";
import { mapOfNpc, NpcTile, skillsByName, type NpcFiles } from "./npcs";
import { detailsOf, kindOf, listed, several, some } from "./words";

interface Person {
  name: string;
  at: readonly Point[];
}

const NO_FOES: readonly Point[] = [];

/** The ground around somebody, with the foes that drop what they take. The first one stands out. */
export function Around({ map, people, foes = NO_FOES }: { map: MapOf; people: readonly Person[]; foes?: readonly Point[] }) {
  const outline = useOutline(map.id, map.hasGround);
  const ground = useMemo(() => outline && <path className="ground" d={outline.path} />, [outline]);
  const crowds = useMemo(() => [{ at: foes }], [foes]);
  if (!outline) return <div className="board" />;
  return (
    <Board
      label={people.length > 0 ? `Where ${listed(people.map((it) => it.name))} ${people.length === 1 ? "stands" : "stand"} on ${map.name}` : map.name}
      area={outline}
      ground={ground}
      land={{ map: map.id, within: [outline.path] }}
      crowds={crowds}
      marks={({ at: place }) =>
        people
          .flatMap(({ name, at }, index) => at.map(([x, y]) => ({ name, x, y, isFirst: index === 0 })))
          .reverse()
          .map(({ name, x, y, isFirst }) => {
            const [left, top] = place(x, y);
            return (
              <g key={`${name} ${x} ${y}`} transform={`translate(${Math.round(left)} ${Math.round(top)})`}>
                <path className={isFirst ? "person" : "person is-other"} d="M0-8 8 0 0 8-8 0z" />
                <text x={12} y={5}>
                  {name}
                </text>
              </g>
            );
          })
      }
    />
  );
}

export function NpcPage({ files, chosen, slug }: { files: NpcFiles; chosen: Chosen; slug: string }) {
  const { mode } = chosen;
  const now = useNow();
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const rows = useMemo(() => npcRows(files.npcs.npcs, files.npcs.places, maps), []);
  const items = useMemo(() => new Map(files.items.items.map((it) => [it.name, it])), []);
  const skills = useMemo(() => skillsByName(files.foes.skills), []);
  const row = rows.find(({ npc }) => npc.slug === slug);
  const [picked, setPicked] = useState<number | null>(null);
  const shown = row?.on.find(({ map }) => map.id === picked) ?? row?.on.find(({ map }) => map.slug === now.map) ?? row?.on[0];
  const wants = row?.takes?.[0];

  /** Everybody who drops what this one takes. */
  const dropping = useMemo(() => {
    if (!wants) return [];
    const own = files.foes.foes.filter((it) => it.drops.some(([item]) => item === wants));
    return foeRows({ ...files.foes, foes: own }, maps, mode).flatMap(({ foe }) => spotsIn(foe, mode));
  }, [wants, mode]);
  const here = useMemo(() => dropping.filter(([map]) => map === shown?.map.id).map(([, , , x, y]): Point => [x, y]), [dropping, shown?.map.id]);
  if (!row) return <Nobody tool="npcs" list="NPCs" />;

  const { npc, takes, names } = row;
  const { one } = kindOf(npc);
  const goods = npc.wares.filter((it) => it.kind !== "skill");
  const taught = npc.wares.filter((it) => it.kind === "skill");
  const isSame = takes !== null && goods.every((it) => it.costs.length === 1 && it.costs[0]![0] === takes[0] && it.costs[0]![1] === takes[1]);
  const at = shown ? npc.spots.filter(([map]) => map === shown.map.id).map(([, x, y]): Point => [x, y]) : [];
  const others = takes ? rows.filter((it) => it !== row && it.npc.wares.some((ware) => ware.kind === "collector" && ware.costs.some(([item]) => item === takes[0]))) : [];
  const near = shown ? rows.filter((it) => it !== row && TRADES.includes(it.npc.kind) && it.where.maps.has(shown.map.id)) : [];
  // Those that begin here come first
  const quests = [...npc.quests].sort((a, b) => Number(b[1]) - Number(a[1]));
  const item = takes && items.get(takes[0]);
  const showFoes = item && linkTo("map-viewer", null, { drops: item.slug, map: here.length > 0 ? shown?.map.slug : null, mode });
  const services = npc.services.filter((it) => it !== npc.kind && it.toLowerCase() !== one.toLowerCase());
  const about = [
    `${one || (services[0] ? capital(services[0]) : quests[0]?.[1] ? "Gives quests" : "Somebody")}${names.length > 0 ? ` in ${some(names, 2)}` : ""}.`,
    takes ? `Takes ${several(takes[1], takes[0])} for one thing.` : "",
  ].join(" ");
  const everywhere = onMaps(maps, dropping.map(([map]) => map));
  const all = mapOfNpc(row, shown?.map.slug);

  return (
    <DetailPage
      tool="npcs"
      list="NPCs"
      name={npc.name}
      picture={<Portrait file={npc.picture} sign={kindOf(npc).sign} of={npc.profession} />}
      about={about.trim()}
      source={npc.source}
      buttons={
        <>
          {all && <MainButton href={all}>Show on the map</MainButton>}
          {shown?.map.from && at[0] && (
            <a className="button" href={linkTo("route-planner", null, { map: shown.map.slug, to: at[0].map(Math.round).join(",") })}>
              <Sign of="route" size={15} />
              Plan the way
            </a>
          )}
        </>
      }
    >
      <div className="column">
        {goods.length > 0 && (
          <Pane title={`What ${npc.name} gives`} more={`${count(goods.length, "thing")}${isSame ? `, for ${several(takes[1], takes[0])} each` : ""}`}>
            <ul className="links wares">
              <Some all={goods} most={14} what="things">
                {(ware) => {
                  const { needs, lines } = detailsOf(ware);
                  const known = items.get(ware.name);
                  const costs = [...(ware.gold ? [`${amount(ware.gold)} gold`] : []), ...ware.costs.map(([name, count]) => several(count, name))];
                  return (
                    <li key={`${ware.name} ${ware.details}`}>
                      <ItemTile name={ware.name} kind={known?.kind ?? (gotOf(ware) === "weapon" ? "weapon" : null)} />
                      <span>
                        {needs && <i>{needs}</i>}
                        {known ? (
                          <a href={linkTo("items", known.slug)}>
                            <b>{ware.name}</b>
                          </a>
                        ) : (
                          <b>{ware.name}</b>
                        )}
                        {lines.map((it) => (
                          <small key={it}>{it}</small>
                        ))}
                        {!isSame && costs.length > 0 && <small>{`For ${listed(costs)}`}</small>}
                      </span>
                    </li>
                  );
                }}
              </Some>
            </ul>
          </Pane>
        )}
        {taught.length > 0 && (
          <Pane title="Skills to learn" more={String(taught.length)}>
            <div className="taught">
              {taught.map(({ name }) => {
                const skill = skills.get(name) ?? { name, profession: null, elite: false };
                return <SkillTile key={name} name={name} profession={skill.profession} elite={skill.elite} title={name} />;
              })}
            </div>
          </Pane>
        )}
        {(npc.quests.length > 0 || (goods.length === 0 && taught.length === 0)) && (
          <Pane title={npc.quests.length > 0 ? "Quests" : "What is known"}>
            {npc.quests.length > 0 ? (
              <ul className="links">
                <Some all={quests} most={14} what="quests">
                  {([name, isGiven, page]) => <Line key={name} href={page && linkTo("quests", page)} name={name} right={isGiven ? "gives it" : "is part of it"} />}
                </Some>
              </ul>
            ) : (
              <p className="empty">{services.length > 0 ? `By the wiki: ${listed(services)}.` : "The wiki names nothing that one can get or do here."}</p>
            )}
          </Pane>
        )}
      </div>
      <Pane
        kind="wide with-board"
        title="Where"
        more={shown ? `${nameOfMap(shown.map)}${at.length === 1 ? `, at ${at[0]![0]}, ${at[0]![1]}` : ""}` : undefined}
        right={
          row.on.length > 1 && (
            <select aria-label="Map" value={shown?.map.id} onChange={(event) => setPicked(Number(event.currentTarget.value))}>
              {row.on.map(({ map }) => (
                <option key={map.id} value={map.id}>
                  {nameOfMap(map)}
                </option>
              ))}
            </select>
          )
        }
        foot={here.length > 0 && takes ? <span className="with-dot is-foe">{`${count(here.length, "foe")} that can drop ${several(2, takes[0]).slice(2)}`}</span> : undefined}
      >
        {shown ? (
          <Around map={shown.map} people={[{ name: npc.name, at }]} foes={here} />
        ) : (
          <p className="empty">{names.length > 0 ? `Nobody has recorded the place yet. The wiki names ${listed(names)}.` : "The wiki names no map."}</p>
        )}
      </Pane>
      <div className="column">
        {takes && (
          <Pane title={`What ${npc.name} takes`}>
            <ul className="links">
              <Line
                href={item && linkTo("items", item.slug)}
                picture={<ItemTile name={takes[0]} kind={item?.kind} />}
                name={several(takes[1], takes[0])}
                about={here.length > 0 ? `${count(here.length, "foe")} on this map can drop them` : everywhere.length > 0 ? `${count(dropping.length, "foe")} on ${count(everywhere.length, "other map")} can drop them` : undefined}
              />
            </ul>
            {showFoes && dropping.length > 0 && <MainButton href={showFoes}>Show these foes</MainButton>}
          </Pane>
        )}
        {others.length > 0 && (
          <Pane title="Others who take them">
            <ul className="links">
              {others.map((it) => (
                <Line key={it.npc.slug} href={linkTo("npcs", it.npc.slug)} picture={<NpcTile npc={it.npc} />} name={it.npc.name} about={some(it.names, 1)} right={count(it.npc.wares.length, "thing")} />
              ))}
            </ul>
          </Pane>
        )}
        {shown && near.length > 0 && (
          <Pane title={`Also in ${shown.map.name}`} more={`${near.length} who trade`} foot={<a href={linkTo("npcs", null, { trades: "all", map: shown.map.slug })}>All of them</a>}>
            <ul className="links">
              {near.slice(0, 6).map((it) => (
                <Line key={it.npc.slug} href={linkTo("npcs", it.npc.slug)} picture={<NpcTile npc={it.npc} />} name={it.npc.name} right={kindOf(it.npc).one} />
              ))}
            </ul>
          </Pane>
        )}
      </div>
    </DetailPage>
  );
}
