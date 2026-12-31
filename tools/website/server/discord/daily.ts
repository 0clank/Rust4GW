// Writes the Zaishen quests of each day into one channel of Discord. The channel gives an address for that, a webhook:
// https://docs.discord.com/developers/resources/webhook#execute-webhook

import { and, eq } from "drizzle-orm";
import { questDay } from "../../src/today/rotation.ts";
import type { Today } from "../../src/today/today.ts";
import type { Store } from "../store/open.ts";
import { counted } from "../store/tables.ts";
import { messageOf } from "./today.ts";

const PATIENCE = 10_000;
const NAME = "post today";

export interface Channel {
  webhook: string;
  /** The address of this website, for the links. */
  origin: string;
}

/** `null` if Coolify was not told where to write. */
export function channelFrom({ DISCORD_TODAY_WEBHOOK: webhook, SERVICE_URL_PAGES_8080: own }: Record<string, string | undefined>): Channel | null {
  if (!webhook) return null;
  // Whoever has this address can write there, so no message says it
  if (!/^https:\/\/(?:(?:ptb|canary)\.)?discord(?:app)?\.com\/api\/webhooks\/\d+\/[\w-]+$/.test(webhook.trim())) throw new Error("DISCORD_TODAY_WEBHOOK has to be the address of a webhook, as Discord shows it.");
  if (!own || !URL.canParse(own)) throw new Error("SERVICE_URL_PAGES_8080 has to be the address of this website, for the links.");
  const { protocol, hostname } = new URL(own);
  // The port is only for Coolify
  return { webhook: webhook.trim(), origin: `${protocol}//${hostname}` };
}

/** Writes the quests of today, unless they are there already. The database remembers it, so that a new start of the server does not write them again. */
export async function postDay(store: Store, { webhook, origin }: Channel, read: (day: string) => Promise<Today>, now = Date.now(), ask: typeof fetch = fetch): Promise<void> {
  const day = questDay(now);
  const written = and(eq(counted.day, day), eq(counted.what, NAME));
  if ((await store.select().from(counted).where(written)).length > 0) return;
  const message = messageOf(await read(day), origin);
  // Two servers run for a moment while a new version starts. Only one of them gets a line
  const own = await store.insert(counted).values({ day, what: NAME, count: 1 }).onConflictDoNothing().returning();
  if (own.length === 0) return;
  const forget = () => store.delete(counted).where(written);
  const answer = await ask(`${webhook}?wait=true&with_components=true`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ ...message, allowed_mentions: { parse: [] } }),
    signal: AbortSignal.timeout(PATIENCE),
  }).catch(async (error: unknown) => {
    await forget();
    throw error;
  });
  if (answer.ok) return;
  await forget();
  throw new Error(`Discord did not take the quests of the day: ${answer.status} ${(await answer.text()).slice(0, 300)}`);
}
