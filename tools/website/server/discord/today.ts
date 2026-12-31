// The Zaishen quests of a day as a message, for /today and for the channel that gets it each day.

import { beginOf, endOf } from "../../src/today/rotation.ts";
import { KINDS, whereIs, type QuestOfDay, type Today } from "../../src/today/today.ts";
import { fileAddress } from "../../src/site/wiki.ts";
import { sharesOf } from "../../src/leaderboard/words.ts";
import { clock } from "../../src/site/words.ts";
import { COLOR, links, plain, type Message } from "./words.ts";

/** Everybody sees it in their own time: https://docs.discord.com/developers/reference#message-formatting */
const time = (at: number, how: "D" | "t" | "R") => `<t:${at / 1000}:${how}>`;

/** The end of a link is a bracket, so there is none in its address. */
const addressIn = (address: string) => address.replaceAll("(", "%28").replaceAll(")", "%29");

function linesOf(quest: QuestOfDay, origin: string): string {
  const { name, wiki, targets, team } = quest;
  const elites = targets.flatMap((it) => it.elites.map((one) => plain(one.name)));
  const lines = [
    `**[${plain(name)}](${addressIn(wiki)})**${whereIs(quest) ? `, ${plain(whereIs(quest))}` : ""}`,
    ...(elites.length > 0 ? [`Elite skill: ${[...new Set(elites)].join(", ")}`] : []),
    ...(team?.isFromHere ? [`Best team here: [${plain(team.name)}](${origin}${team.link}), ${sharesOf(team.result)} runs${team.result.seconds ? `, ${clock(team.result.seconds)}` : ""}`] : []),
  ];
  return lines.join("\n");
}

export function messageOf({ day, quests }: Today, origin: string): Message {
  const page = `${origin}/today?day=${day}`;
  const picture = quests.flatMap((it) => it.targets).find((it) => it.picture)?.picture;
  return {
    embeds: [
      {
        title: "Today's Zaishen quests",
        url: page,
        description: `${time(beginOf(day), "D")}. New ones come ${time(endOf(day), "R")}, at ${time(endOf(day), "t")}.`,
        ...(picture ? { thumbnail: { url: fileAddress(picture) } } : {}),
        fields: quests.map((it) => ({ name: KINDS[it.kind].name, value: linesOf(it, origin) })),
        color: COLOR,
        footer: { text: "From the Guild Wars Wiki. The teams are from our simulation, which is not the game itself" },
      },
    ],
    components: links([["Maps and teams", page]]),
  };
}
