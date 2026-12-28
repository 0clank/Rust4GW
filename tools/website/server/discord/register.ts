// Tells Discord which commands there are. That needs no password of a bot, only the values for signing in with Discord:
// https://docs.discord.com/developers/interactions/application-commands#authorizing-your-application

import { COMMANDS } from "./commands.ts";

const DISCORD = "https://discord.com/api/v10";
const PATIENCE = 10_000;
/** Servers and people can both add it, and it answers everywhere where they write. */
const EVERYWHERE = { integration_types: [0, 1], contexts: [0, 1, 2] };

async function answerOf(answer: Response, what: string): Promise<unknown> {
  if (!answer.ok) throw new Error(`Discord did not ${what}: ${answer.status} ${(await answer.text()).slice(0, 300)}`);
  return answer.json();
}

/** Replaces all commands of the application by ours, so it can be done again and again. */
export async function register({ id, secret }: { id: string; secret: string }, ask: typeof fetch = fetch): Promise<void> {
  const signIn = await ask(`${DISCORD}/oauth2/token`, {
    method: "POST",
    headers: { authorization: `Basic ${Buffer.from(`${id}:${secret}`).toString("base64")}` },
    body: new URLSearchParams({ grant_type: "client_credentials", scope: "applications.commands.update" }),
    signal: AbortSignal.timeout(PATIENCE),
  });
  const { access_token } = (await answerOf(signIn, "let the bot in")) as { access_token: string };
  const done = await ask(`${DISCORD}/applications/${id}/commands`, {
    method: "PUT",
    headers: { authorization: `Bearer ${access_token}`, "content-type": "application/json" },
    body: JSON.stringify(COMMANDS.map(({ about }) => ({ type: 1, ...about, ...EVERYWHERE }))),
    signal: AbortSignal.timeout(PATIENCE),
  });
  await answerOf(done, "take the commands");
}

/** Where somebody adds the bot to a server or to their own account. */
export const linkToAdd = (id: string) => `https://discord.com/oauth2/authorize?client_id=${id}`;
