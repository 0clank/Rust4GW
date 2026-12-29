// The list of all quests and missions: /quests

import { useMemo } from "react";
import { QUEST_KINDS, type Files, type QuestKind, type QuestOf } from "../site/data";
import { linkTo } from "../site/now";
import { QUEST_NAMES } from "../site/quests";
import { ClassTile, Sign } from "../site/ui";
import { amount, capital, count } from "../site/words";
import { Check, Classes, Lines, List, ListPage, Part, Toggles, usePlaces, type Chip, type Chosen, type Column } from "./frame";
import { byStory, isWantedQuest, questRows, type QuestRow, type RewardKind, type SkillNames, type WantedQuest } from "./model";
import { alsoGives, REWARDS, rewardWords, some } from "./words";

export type QuestFiles = Pick<Files, "maps" | "npcs" | "quests" | "items" | "start">;

export interface KnownSkill {
  name: string;
  profession: string | null;
  elite: boolean;
}

/** All quests with where they begin, and what one needs to tell their rewards. */
export function useQuests(files: QuestFiles) {
  return useMemo(() => {
    const maps = new Map(files.maps.maps.map((it) => [it.id, it]));
    const skills = new Map(files.start.skills.map(([, name, profession, elite]): [string, KnownSkill] => [name, { name, profession, elite: elite === 1 }]));
    return { maps, skills, rows: questRows(files.quests, files.npcs, maps, skills) };
  }, []);
}

export const QuestTile = ({ kind }: Pick<QuestOf, "kind">) => (
  <span className={`npc-tile is-quest-${kind}`}>
    <Sign of={kind === "mission" ? "flag" : "quest"} />
  </span>
);

/** The map viewer where it begins: at the one who gives it, or on the mission. */
export function mapOfQuest({ quest, givers, on, where }: QuestRow, maps: SkillMaps, map: string | null = null): string | null {
  const [giver] = givers;
  if (giver && where.maps.size > 0) return linkTo("map-viewer", null, { npc: giver.slug, map: on.find((it) => it.map.slug === map)?.map.slug ?? on[0]?.map.slug });
  const [mission] = quest.kind === "mission" ? where.maps : [];
  return mission === undefined ? null : linkTo("map-viewer", null, { map: maps.get(mission)?.slug });
}
type SkillMaps = ReadonlyMap<number, { slug: string }>;

/** "Main quest, for Assassin" */
export const kindWords = ({ kind, classes }: QuestOf) => [QUEST_NAMES[kind].one, classes.length > 0 ? `for ${some(classes.map(capital), 2)}` : ""].filter(Boolean).join(", ");

const giverOf = ({ givers }: QuestRow) => some(givers.map((it) => it.name), 1);

const columns = (skills: SkillNames): Column<QuestRow>[] => [
  {
    key: "name",
    name: "Quest",
    order: (a, b) => a.quest.name.localeCompare(b.quest.name),
    cell: ({ quest }) => (
      <span className="named">
        <QuestTile kind={quest.kind} />
        <b>{quest.name}</b>
      </span>
    ),
  },
  {
    key: "story",
    name: "Kind",
    order: byStory,
    cell: ({ quest }) => (
      <span className="tiles kind-of-quest">
        {QUEST_NAMES[quest.kind].one}
        {quest.classes.slice(0, 2).map((it) => (
          <ClassTile key={it} of={it} />
        ))}
      </span>
    ),
  },
  { key: "from", name: "From", order: (a, b) => (giverOf(a) || "~").localeCompare(giverOf(b) || "~") || byStory(a, b), cell: giverOf },
  { key: "map", name: "Where", order: (a, b) => (a.names[0] ?? "~").localeCompare(b.names[0] ?? "~") || byStory(a, b), cell: ({ names }) => some(names, 1) },
  { key: "experience", name: "Experience", isNumber: true, order: (a, b) => b.experience - a.experience || byStory(a, b), cell: ({ experience }) => (experience > 0 ? amount(experience) : "") },
  { key: "gold", name: "Gold", isNumber: true, order: (a, b) => b.gold - a.gold || byStory(a, b), cell: ({ gold }) => (gold > 0 ? amount(gold) : "") },
  { key: "also", name: "Also gives", cell: ({ quest }) => alsoGives(quest, skills) },
];

const ONLY = { repeatable: "Can be done again", alone: "Without a party", difficult: "Difficult" };

export function QuestsPage({ files, chosen }: { files: QuestFiles; chosen: Chosen }) {
  const { address, set } = chosen;
  const { maps, skills, rows } = useQuests(files);
  const byPlace = usePlaces(chosen, files.maps.maps);
  const shown = useMemo(() => columns(skills), []);
  const byKind = useMemo(() => Map.groupBy(rows, ({ quest }) => quest.kind), []);

  const kind = QUEST_KINDS.find((it) => it === address.get("kind")) ?? null;
  const asked = address.get("gives");
  const reward = asked !== null && asked in REWARDS ? (asked as RewardKind) : null;
  const wanted: WantedQuest = {
    ...byPlace.wanted,
    text: chosen.text,
    kind,
    profession: address.get("class"),
    reward,
    isRepeatable: address.has("repeatable"),
    isAlone: address.has("alone"),
    isMaster: address.has("difficult"),
  };
  const found = useMemo(() => rows.filter((it) => isWantedQuest(it, wanted)), [JSON.stringify(wanted)]);

  const chips: Chip[] = [
    ...(kind ? [{ name: QUEST_NAMES[kind].many, clear: { kind: null } }] : []),
    ...byPlace.chips,
    ...(wanted.profession ? [{ name: `Only for ${capital(wanted.profession)}`, clear: { class: null } }] : []),
    ...(reward ? [{ name: `Gives: ${REWARDS[reward]}`, clear: { gives: null } }] : []),
    ...Object.entries(ONLY).flatMap(([key, name]) => (address.has(key) ? [{ name, clear: { [key]: null } }] : [])),
  ];
  return (
    <ListPage
      title="Quests"
      hint="Quest, who gives it, or a reward"
      chosen={chosen}
      chips={chips}
      counted={found.length === rows.length ? count(rows.length, "quest") : `${amount(found.length)} of ${count(rows.length, "quest")}`}
      show={`Show ${count(found.length, "quest")}`}
      filters={
        <>
          <Part name="Kind">
            <Lines
              options={[{ value: null, name: "All", count: rows.length }, ...QUEST_KINDS.map((it: QuestKind) => ({ value: it, name: QUEST_NAMES[it].many, count: byKind.get(it)?.length ?? 0 }))]}
              value={kind}
              choose={(value) => set({ kind: value })}
            />
          </Part>
          <Part name="Where it begins">
            {byPlace.choices}
            {byPlace.mine}
          </Part>
          <Part name="Only for class">
            <Classes value={wanted.profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Gives">
            <Toggles options={Object.entries(REWARDS).map(([value, name]) => ({ value, name }))} value={reward} choose={(value) => set({ gives: value })} />
          </Part>
          <Part name="Only">
            {Object.entries(ONLY).map(([key, name]) => (
              <Check key={key} name={name} is={address.has(key)} set={(is) => set({ [key]: is ? "1" : null })} />
            ))}
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={shown}
        sort="story"
        chosen={chosen}
        keyOf={({ quest }) => quest.slug}
        map={(row) => mapOfQuest(row, maps, address.get("map"))}
        details={({ quest }) => linkTo("quests", quest.slug)}
        opensDetails
        short={({ quest, names, experience, givers }) => ({
          picture: <QuestTile kind={quest.kind} />,
          name: quest.name,
          about: [QUEST_NAMES[quest.kind].one, givers[0] ? `${givers[0].name}${names.length > 0 ? ` in ${some(names, 1)}` : ""}` : some(names, 1), experience > 0 ? rewardWords("Experience", experience, "experience") : ""].filter(Boolean).join(", "),
        })}
        foot="Main quests and missions stand in the order of the story."
        empty="No quest is like that. Take a filter away."
      />
    </ListPage>
  );
}
