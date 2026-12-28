// The page of one kind of foe: /foes/am-fah-marksman

import { useMemo, useRef, type ReactNode } from "react";
import { slugOf, type FoeOf, type ItemOf, type MapOf, type SkillOf } from "../site/data";
import { linkTo } from "../site/now";
import { ItemTile, Portrait, SkillTile, useSeen, useWiki } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { HowDangerous } from "./danger";
import { alsoNamed, DetailPage, Facts, Line, MainButton, Minis, Nobody, OnlyIn, Pane, type OnGround } from "./details";
import { mapOfFoe, type FoeFiles } from "./foes";
import type { Chosen } from "./frame";
import { dropKind, dropsOf, foeRows, levelsIn, namesOf, range, spotsIn } from "./model";
import { armorOf, healthOf } from "./strength";
import { listed } from "./words";

function sentence(foe: FoeOf): string {
  const what = [foe.boss ? "boss" : "", [foe.profession, foe.secondary].filter(Boolean).join(" and "), foe.creature?.toLowerCase(), foe.armies[0] ? `one of the ${foe.armies[0]}` : ""].filter(Boolean).join(", ");
  const [normal, hard] = [levelsIn(foe, "normal"), levelsIn(foe, "hard")];
  const levels = normal.length > 0 ? `Level ${range(normal)}${hard.length > 0 && range(hard) !== range(normal) ? `, and ${range(hard)} in hard mode` : ""}.` : hard.length > 0 ? `Level ${range(hard)} in hard mode.` : "";
  return [what ? `${capital(what)}.` : "", levels].filter(Boolean).join(" ");
}

function SkillLine({ skill, onlyIf }: { skill: SkillOf; onlyIf?: string }) {
  const box = useRef<HTMLLIElement>(null);
  const said = useWiki(skill.name, useSeen(box));
  const kind = `${skill.elite ? "Elite " : ""}${skill.type}`;
  return (
    <li ref={box} className="skill-line">
      <SkillTile {...skill} />
      <span>
        <a href={linkTo("foes", null, skill.elite && skill.isForPlayers ? { elite: "all", skill: slugOf(skill.name) } : { skill: slugOf(skill.name) })} title={`Who else has ${skill.name}`}>
          <b>{skill.name}</b>
        </a>
        <small>{said ? `${capital(kind)}. ${said.words}` : capital(kind)}</small>
        {onlyIf && <small className="fair">{`Only ${onlyIf}`}</small>}
      </span>
    </li>
  );
}

const noteOf = (item: ItemOf | undefined) => {
  if (!item) return "";
  if (item.taken.length > 0) return count(item.taken.length, "collector");
  const kind = dropKind(item);
  return kind === "other" ? "" : (item.kind ?? "");
};

export function FoePage({ files, chosen, slug }: { files: FoeFiles; chosen: Chosen; slug: string }) {
  const { mode } = chosen;
  const maps = useMemo(() => new Map(files.maps.maps.map((it) => [it.id, it])), []);
  const items = useMemo(() => new Map(files.items.items.map((it) => [it.name, it])), []);
  const foe = files.foes.foes.find((it) => it.slug === slug);
  const row = useMemo(() => foe && foeRows({ ...files.foes, foes: [foe] }, maps, mode)[0], [foe, mode]);
  if (!foe || !row) return <Nobody tool="foes" list="foes" />;

  const { skills, places, levels } = files.foes;
  const health = healthOf(foe, mode, levels);
  const armor = armorOf(foe, mode, levels);
  const ranks = foe.ranks[mode].length > 0 ? foe.ranks[mode] : [];
  const about = (is: boolean, value: string) => (is ? <span title="What most foes of this level have">{`about ${value}`}</span> : value);
  const facts: [string, ReactNode][] = [
    ...(row.levels.length > 0 ? [["Level", range(row.levels)] as [string, string]] : []),
    ...(health ? [["Health", about(health.isGuess, amount(health.health))] as [string, ReactNode]] : []),
    ...armor.all.map(([name, value]): [string, ReactNode] => [name, about(armor.isGuess, String(value))]),
    ...ranks.map(([name, rank]): [string, string] => [name, String(rank)]),
    ...(foe.weak.length > 0 ? [["Weak against", listed(foe.weak)] as [string, string]] : []),
    ...(foe.resists.length > 0 ? [["Strong against", listed(foe.resists)] as [string, string]] : []),
    ...(foe.fleshy === false ? [["Has no flesh", "no bleeding, disease or poison"] as [string, string]] : []),
  ];

  // Places from recordings, and for bosses also those from a list, which are only about right
  const recorded: OnGround[] = row.on.map(({ map, count }) => ({ map, count, points: spotsIn(foe, mode).filter(([id]) => id === map.id).map(([, , , x, y]) => [x, y] as const) }));
  const listedAt = Map.groupBy(foe.about.filter((it) => (mode === "hard" || !it.hardOnly) && !row.on.some(({ map }) => map.id === it.map)), (it) => it.map);
  const guessed = [...listedAt].flatMap(([id, all]): OnGround[] => {
    const map = maps.get(id);
    return map ? [{ map, points: [], gold: all.map(({ x, y }) => [x, y] as const) }] : [];
  });
  const shown = [...recorded, ...guessed];
  const others = namesOf([...shown.map(({ map }) => map.name), ...foe.places.map((at) => places[at]!.name)]).filter((name) => !shown.some(({ map }) => map.name === name));
  const link = (map: MapOf) => linkTo("map-viewer", null, { foe: foe.slug, map: map.slug, mode });
  const all = mapOfFoe(row, mode);
  const drops = dropsOf(foe, items);
  return (
    <DetailPage
      tool="foes"
      list="Foes"
      name={foe.name}
      picture={<Portrait file={foe.picture} sign={foe.boss ? "skull" : "user"} of={foe.profession} />}
      about={sentence(foe)}
      source={foe.source}
      buttons={all && <MainButton href={all}>{row.spots > 0 ? `Show its ${count(row.spots, "place")}` : "Show on the map"}</MainButton>}
    >
      <div className="column">
        <Pane
          title="In a fight"
          right={
            <div className="toggles">
              {(["normal", "hard"] as const).map((it) => (
                <button key={it} type="button" aria-pressed={it === mode} onClick={() => chosen.setMode(it)}>
                  {capital(it)}
                </button>
              ))}
            </div>
          }
          foot={foe.note ? foe.note : undefined}
        >
          {facts.length > 0 ? <Facts all={facts} /> : <p className="empty">Neither the wiki nor a recording says how strong it is.</p>}
        </Pane>
        <HowDangerous name={foe.name} on={foeRows({ ...files.foes, foes: [foe] }, maps, "hard")[0]!.on.map((it) => it.map)} maps={maps} />
      </div>
      <Pane
        kind="wide"
        title="Where it stands"
        more={row.spots > 0 ? `${count(row.spots, "place")} on ${count(row.on.length, "recorded map")}` : guessed.length > 0 ? "about right, from the wiki" : undefined}
        foot={recorded.length > 0 && guessed.length > 0 ? `Golden places are only about right. ${alsoNamed(others)}` : shown.length > 0 ? alsoNamed(others) || undefined : undefined}
      >
        {shown.length > 0 ? (
          <Minis all={shown} href={link} />
        ) : (
          <OnlyIn chosen={chosen} isThere={foe.spots.length > 0}>
            {others.length > 0
              ? `Nobody has recorded it${foe.spots.length > 0 ? ` in ${mode} mode` : ""} yet. The wiki names ${listed(others)}.`
              : "Nobody knows where it is: it has no recording, and the wiki names no map."}
          </OnlyIn>
        )}
      </Pane>
      <div className="column">
        <Pane title="What it drops" more={drops.length > 0 ? count(drops.length, "item") : undefined} foot="It can also drop gold, weapons and runes, as all foes do.">
          {drops.length > 0 ? (
            <ul className="links">
              {drops.map(({ name, item, onlyIf }) => (
                <Line key={name} href={item && linkTo("items", item.slug)} picture={<ItemTile name={name} kind={item?.kind} />} name={name} about={onlyIf && `Only ${onlyIf}`} right={noteOf(item)} />
              ))}
            </ul>
          ) : (
            <p className="empty">The wiki names nothing special.</p>
          )}
        </Pane>
        <Pane title="Its skills" more={foe.skills.length > 0 ? String(foe.skills.length) : undefined}>
          {foe.skills.length > 0 ? (
            <ul className="links">
              {[...foe.skills]
                .sort(([a], [b]) => Number(skills[b]!.elite) - Number(skills[a]!.elite))
                .map(([at, onlyIf]) => (
                  <SkillLine key={at} skill={skills[at]!} onlyIf={onlyIf} />
                ))}
            </ul>
          ) : (
            <p className="empty">The wiki has no skills of it.</p>
          )}
        </Pane>
      </div>
    </DetailPage>
  );
}
