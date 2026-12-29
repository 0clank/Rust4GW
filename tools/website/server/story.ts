// The main quests and missions of world/world.db for the page of the campaign.

import type { Database, SqlValue } from "sql.js";
import { CAMPAIGNS, type Chapter, type Story } from "../src/campaign/story";
import { slugOf } from "../src/site/data";

/** The wiki says what a page is about if something else has the same name: "Ruins of Surmia (quest)". */
const plain = (name: string) => name.replace(/ \((\w+ )?quest\)$/, "");
/** What editors of the wiki add to the words of the game. */
const withoutSic = (step: string) => step.replace(/ ?\[ ?sic ?\]/g, "");
/** "You have [5] group[s] left", as the wiki writes numbers that change. */
const clean = (step: string) => withoutSic(step).replace(/\[s\]/g, "s").replace(/\[(\d+)\]/g, "$1").replace(/\[(\d+)\.{2,3}(\d+)\]/g, "$1 to $2").trim();

function rowsOf(db: Database, sql: string): Record<string, SqlValue>[] {
  const [answer] = db.exec(sql);
  return (answer?.values ?? []).map((values) => Object.fromEntries(answer!.columns.map((name, at) => [name, values[at]!])));
}

export function readStory(db: Database): Story {
  const steps = Map.groupBy(rowsOf(db, "SELECT quest, step FROM wiki_quest_step ORDER BY quest, place"), (it) => String(it.quest).toLowerCase());
  const all = rowsOf(
    db,
    `SELECT m.campaign, m.chapter, m.profession, m.is_native, m.only_if, q.name, q.kind
     FROM wiki_main_quest m JOIN wiki_quest q ON q.name = m.quest ORDER BY m.campaign, m.place`,
  );
  const campaigns = CAMPAIGNS.map((name) => {
    const chapters: Chapter[] = [];
    for (const it of all.filter((row) => row.campaign === name)) {
      // The story can come back to a place, and then that is a chapter of its own
      if (chapters.at(-1)?.name !== it.chapter) chapters.push({ name: String(it.chapter), parts: [] });
      chapters.at(-1)!.parts.push({
        slug: slugOf(String(it.name)),
        name: plain(String(it.name)),
        isMission: it.kind === "Mission",
        steps: (steps.get(String(it.name).toLowerCase()) ?? []).map((row) => clean(String(row.step))),
        profession: it.profession === null ? null : String(it.profession).toLowerCase(),
        isNative: it.is_native === null ? null : it.is_native === 1,
        onlyIf: it.only_if === null ? null : String(it.only_if),
      });
    }
    return { slug: slugOf(name), name, chapters };
  });
  return { campaigns };
}
