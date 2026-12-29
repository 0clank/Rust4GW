// The page of one quest or mission: /quests/track-down-panaku

import { useMemo, useState } from "react";
import type { Point } from "../site/board";
import type { MapOf, NpcOf, QuestOf } from "../site/data";
import { linkTo, nameOfMap, useNow } from "../site/now";
import { QUEST_NAMES } from "../site/quests";
import { ClassTile, ItemTile, Portrait, Sign, SkillTile } from "../site/ui";
import { capital } from "../site/words";
import { DetailPage, Facts, Line, MainButton, Nobody, Pane } from "./details";
import type { Chosen } from "./frame";
import { classOf, linked, partsOf, rewardKind, type QuestRow } from "./model";
import { Around } from "./npc";
import { kindWords, mapOfQuest, QuestTile, useQuests, type KnownSkill, type QuestFiles } from "./quests";
import { kindOf, listed, plural, REWARD_SIGNS, rewardWords, some, stepOf } from "./words";

function About({ quest, givers, names }: QuestRow) {
  const { kind, campaign, story, classes, isRepeatable, isMaster } = quest;
  const from = givers.length > 0 ? `You get it from ${listed(givers.map((it) => it.name))}${names.length > 0 ? ` in ${some(names, 2)}` : ""}.` : "";
  return [
    `${QUEST_NAMES[kind].one}${campaign && campaign !== "Core" ? ` of ${campaign}` : ""}${story ? `, in the chapter “${story.chapter}”` : ""}${classes.length > 0 ? `, only for ${listed(classes.map(plural))}` : ""}.`,
    from,
    kind === "mission" && names.length > 0 && !story?.chapter.startsWith(names[0]!) ? `It is in ${names[0]}.` : "",
    isRepeatable ? "It can be done again." : "",
    isMaster ? "The game calls it difficult." : "",
  ].filter(Boolean).join(" ");
}

const NEEDS: Record<string, string> = { profession: "Class", character: "Character", level: "Level", campaign: "Campaign", hero: "In the party" };

function Needs({ quest: { needs, isAlone } }: { quest: QuestOf }) {
  const facts = Object.entries(NEEDS).flatMap(([kind, name]): [string, string][] => {
    const own = needs.filter((it) => it.kind === kind).map((it) => it.text);
    return own.length > 0 ? [[name, capital(own.join(kind === "hero" ? " and " : " or "))]] : [];
  });
  const others = needs.filter((it) => !(it.kind in NEEDS));
  if (isAlone) facts.push(["Party", "Nobody, you go alone"]);
  if (facts.length + others.length === 0) return null;
  return (
    <Pane title="What it takes">
      {facts.length > 0 && <Facts all={facts} />}
      {others.length > 0 && (
        <ul className="links">
          {others.map(({ text }) => (
            <li key={text}>
              <div>
                <span>{text}</span>
              </div>
            </li>
          ))}
        </ul>
      )}
    </Pane>
  );
}

function Reward({ it, skills, items }: { it: QuestOf["rewards"][number]; skills: ReadonlyMap<string, KnownSkill>; items: ReadonlyMap<string, { slug: string; kind: string | null }> }) {
  const [what, amount, onlyIf] = it;
  const kind = rewardKind(what, skills);
  const { name, more } = partsOf(what);
  const skill = skills.get(name);
  const item = items.get(name);
  const ofClass = classOf(it);
  const about = [kind === "other" ? "" : more, ofClass ? "" : (onlyIf ?? "")].filter(Boolean).join(", ");
  const picture = skill ? (
    <SkillTile {...skill} />
  ) : kind === "item" ? (
    <ItemTile name={name} kind={item?.kind ?? null} />
  ) : (
    <span className={`npc-tile is-reward-${kind}`}>
      <Sign of={REWARD_SIGNS[kind]} />
    </span>
  );
  return <Line href={item && linkTo("items", item.slug)} picture={picture} name={rewardWords(what, amount, kind)} about={capital(about)} right={ofClass && <ClassTile of={ofClass} />} />;
}

/** The quests before or after this one, each with those that follow on it. */
function Links({ names, all, isAfter }: { names: string[]; all: ReadonlyMap<string, QuestRow>; isAfter: boolean }) {
  return (
    <ul className="links">
      {linked(names, all).map(({ name, row }) => {
        const further = row && isAfter ? row.quest.after : [];
        return (
          <Line
            key={name}
            href={row && linkTo("quests", row.quest.slug)}
            picture={<QuestTile kind={row?.quest.kind ?? "side"} />}
            name={name}
            about={row && [kindWords(row.quest), further.length > 0 ? `then ${some(further, 2)}` : ""].filter(Boolean).join(", ")}
          />
        );
      })}
    </ul>
  );
}

const pointsOn = (npc: NpcOf, map: MapOf) => npc.spots.filter(([id]) => id === map.id).map(([, x, y]): Point => [x, y]);

/** Everybody on this map who has to do with the quest, those who give it first. */
const peopleOn = ({ givers, others }: QuestRow, map: MapOf) => [...givers, ...others].map((it) => ({ name: it.name, at: pointsOn(it, map) })).filter((it) => it.at.length > 0);

export function QuestPage({ files, slug }: { files: QuestFiles; chosen: Chosen; slug: string }) {
  const now = useNow();
  const { maps, skills, rows } = useQuests(files);
  const all = useMemo(() => new Map(rows.map((it) => [it.quest.slug, it])), []);
  const items = useMemo(() => new Map(files.items.items.map((it) => [it.name, it])), []);
  const [picked, setPicked] = useState<number | null>(null);
  const row = all.get(slug);
  if (!row) return <Nobody tool="quests" list="quests" />;

  const { quest, givers, others, on, where, names } = row;
  // Where it was recorded first, and then what only the wiki names
  const ids = new Set([...on.map((it) => it.map.id), ...where.maps]);
  const known = [...ids].flatMap((id) => maps.get(id) ?? []);
  const choice = known.length > 0 ? known.filter((it) => it.hasGround || on.some(({ map }) => map === it)) : [];
  const shown = choice.find((it) => it.id === picked) ?? choice.find((it) => it.slug === now.map) ?? choice[0];
  const people = shown ? peopleOn(row, shown) : [];
  const [giver] = givers;
  const isGiverHere = giver !== undefined && people.some((it) => it.name === giver.name);
  const to = shown && giver ? pointsOn(giver, shown)[0] : undefined;
  const link = mapOfQuest(row, maps, shown?.slug);
  const rewards = [...quest.rewards].sort((a, b) => Number(classOf(a) !== null) - Number(classOf(b) !== null) || Number(a[2] !== undefined) - Number(b[2] !== undefined));

  return (
    <DetailPage
      tool="quests"
      list="Quests"
      name={quest.name}
      picture={
        <span className={`portrait is-quest-${quest.kind}`}>
          <Sign of={quest.kind === "mission" ? "flag" : "quest"} />
        </span>
      }
      about={About(row)}
      source={quest.source}
      buttons={
        <>
          {link && <MainButton href={link}>{giver ? `Show ${giver.name}` : "Show the map"}</MainButton>}
          {shown?.from && to && (
            <a className="button" href={linkTo("route-planner", null, { map: shown.slug, to: to.map(Math.round).join(",") })}>
              <Sign of="route" size={15} />
              Plan the way
            </a>
          )}
          {quest.story && (
            <a className="button" href={linkTo("campaign", quest.slug)}>
              <Sign of="book" size={15} />
              In the campaign
            </a>
          )}
        </>
      }
    >
      <div className="column">
        <Pane title="What to do">
          {quest.steps.length > 0 ? (
            <ol className="steps of-quest">
              {quest.steps.map(stepOf).map(({ text, mark }, at) => (
                <li key={at}>
                  <span>
                    {mark && <b>{mark}</b>}
                    {text}
                  </span>
                </li>
              ))}
            </ol>
          ) : (
            <p className="empty">The wiki does not have what the quest log says here.</p>
          )}
        </Pane>
        <Pane title="Reward">
          {rewards.length > 0 ? (
            <ul className="links">
              {rewards.map((it, at) => (
                <Reward key={at} it={it} skills={skills} items={items} />
              ))}
            </ul>
          ) : (
            <p className="empty">{`We do not have the reward of this ${quest.kind === "mission" ? "mission" : "quest"}. Its wiki page may tell it.`}</p>
          )}
        </Pane>
        <Needs quest={quest} />
      </div>
      <Pane
        kind="wide with-board"
        title={quest.kind === "mission" ? "Where it is" : "Where it begins"}
        more={shown ? nameOfMap(shown) : undefined}
        right={
          choice.length > 1 && (
            <select aria-label="Map" value={shown?.id} onChange={(event) => setPicked(Number(event.currentTarget.value))}>
              {choice.map((it) => (
                <option key={it.id} value={it.id}>
                  {nameOfMap(it)}
                </option>
              ))}
            </select>
          )
        }
        foot={shown && giver && !isGiverHere ? `${giver.name} is on this map, but nobody has recorded where.` : undefined}
      >
        {shown ? <Around map={shown} people={people} /> : <p className="empty">{names.length > 0 ? `By the wiki in ${listed(names)}. We have no picture of that.` : "The wiki does not say where."}</p>}
      </Pane>
      <div className="column">
        <Pane title="What comes next">
          {quest.after.length > 0 ? <Links names={quest.after} all={all} isAfter /> : <p className="empty">Nothing follows on it.</p>}
        </Pane>
        {quest.before.length > 0 && (
          <Pane title="What comes before">
            <Links names={quest.before} all={all} isAfter={false} />
          </Pane>
        )}
        {givers.length + others.length > 0 && (
          <Pane title="Who has to do with it">
            <ul className="links">
              {[...givers, ...others].map((it) => (
                <Line key={it.slug} href={linkTo("npcs", it.slug)} picture={<Portrait file={it.picture} sign={kindOf(it).sign} of={it.profession} />} name={it.name} right={givers.includes(it) ? "gives it" : "is part of it"} />
              ))}
            </ul>
          </Pane>
        )}
      </div>
    </DetailPage>
  );
}
