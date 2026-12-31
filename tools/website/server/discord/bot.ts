// The bot in Discord. It is not a program of its own: Discord sends each command to this website as a request, and shows what comes back.
// https://docs.discord.com/developers/interactions/overview

import { createPublicKey, verify, type KeyObject } from "node:crypto";
import type { Knows } from "../knows.ts";
import { COMMANDS, type Given } from "./commands.ts";
import { ANSWER, ASKED, ONLY_FOR_YOU, type Interaction, type Message } from "./words.ts";

/** Letters. Discord sends far less. */
const LONGEST = 100_000;

/** The key of the application, as the page about it shows it. */
export function readKey(hex: string): KeyObject {
  if (!/^[0-9a-f]{64}$/i.test(hex)) throw new Error("DISCORD_PUBLIC_KEY has to be 64 digits and letters from a to f.");
  // What node wants to have in front of the 32 bytes: https://www.rfc-editor.org/rfc/rfc8410
  return createPublicKey({ key: Buffer.from(`302a300506032b6570032100${hex}`, "hex"), format: "der", type: "spki" });
}

/** Whether Discord has sent this. It tries now and then with a wrong signature, and switches the bot off if that works. */
function isFromDiscord(key: KeyObject, headers: Headers, body: string): boolean {
  const [signature, time] = [headers.get("x-signature-ed25519") ?? "", headers.get("x-signature-timestamp") ?? ""];
  return /^[0-9a-f]{128}$/i.test(signature) && verify(null, Buffer.from(time + body), key, Buffer.from(signature, "hex"));
}

const say = (message: Message) => Response.json({ type: ANSWER.message, data: { ...message, allowed_mentions: { parse: [] } } });

export async function answerDiscord(request: Request, key: KeyObject, knows: Knows, count: (what: string) => void): Promise<Response> {
  const body = await request.text();
  if (body.length > LONGEST || !isFromDiscord(key, request.headers, body)) return new Response("This is not from Discord.", { status: 401 });
  const { type, data } = JSON.parse(body) as Interaction;
  if (type === ASKED.ping) return Response.json({ type: ANSWER.pong });
  const command = COMMANDS.find((it) => it.about.name === data?.name);
  const options = data?.options ?? [];
  if (type === ASKED.autocomplete) {
    const text = options.find((it) => it.focused)?.value;
    // Without a list one can still write
    const choices = await (command?.suggest(knows, String(text ?? "")) ?? Promise.resolve([])).catch(report);
    return Response.json({ type: ANSWER.choices, data: { choices: choices ?? [] } });
  }
  if (type !== ASKED.command || !command) return say({ content: "This bot does not know that command any more.", flags: ONLY_FOR_YOU });
  count(command.about.name);
  const given: Given = Object.fromEntries(options.map((it) => [it.name, String(it.value ?? "")]));
  const message = await command.answer(knows, given, new URL(request.url).origin).catch(report);
  return say(message ?? { content: "Something went wrong. Try it again in a minute.", flags: ONLY_FOR_YOU });
}

const report = (error: unknown): null => {
  console.error("The bot of Discord:", error);
  return null;
};
