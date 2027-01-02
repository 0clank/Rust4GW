import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parseSync } from "vite";
import { expect, test } from "vitest";
import { OURS } from "../server/ours";
import { NOTES } from "../server/route-notes";
import { plain } from "../src/site/words";

const HOME = join(import.meta.dirname, "..");
const BOT = /\bbots?\b/i;
/** What only programs read: how every file of a bot begins. */
const FORMAT = "BotsHub bot";

/** All that a file says to people: what stands between tags, and texts of more than one word or with a capital letter. */
function saidIn(file: string): string[] {
  const said: string[] = [];
  const look = (node: unknown): void => {
    if (Array.isArray(node)) return node.forEach(look);
    if (typeof node !== "object" || node === null) return;
    const { type, value } = node as { type?: string; value?: unknown };
    if (type === "JSXText") said.push(String(value));
    const text = type === "Literal" ? value : type === "TemplateElement" ? (value as { cooked: string }).cooked : null;
    if (typeof text === "string" && /\s|^[A-Z]/.test(text)) said.push(text);
    Object.values(node).forEach(look);
  };
  const { program, errors } = parseSync(file, readFileSync(file, "utf8"));
  expect(errors, file).toEqual([]);
  look(program);
  return said;
}

test("no page and no answer of the server mentions a bot", () => {
  const files = ["src", "server"].flatMap((folder) =>
    readdirSync(join(HOME, folder), { recursive: true, encoding: "utf8" })
      .filter((it) => /\.tsx?$/.test(it) && !it.includes(".test."))
      .map((it) => join(folder, it)),
  );
  const wrong = files.flatMap((file) => saidIn(join(HOME, file)).filter((it) => BOT.test(it) && it !== FORMAT).map((it) => `${file}: ${it.trim()}`));
  expect(wrong).toEqual([]);
});

test("no route mentions a bot, and each note belongs to a route", () => {
  const said = OURS.routes.flatMap(({ id, name, about, legs }) => [name, about, ...legs.flatMap((leg) => leg.steps.map((it) => it.name))].map((it) => `${id}: ${it}`));
  expect(said.filter((it) => BOT.test(it)), "Write a note for it in server/route-notes.ts").toEqual([]);
  const files = new Set(OURS.routes.map((it) => it.file));
  expect(Object.keys(NOTES).filter((it) => !files.has(it))).toEqual([]);
});

test("what goes wrong in the simulation is about the farm", () => {
  // crates/gw-json/src/play/party.rs: check_character
  expect(plain("this bot does not support the profession of the character, Monk. It supports: Ranger")).toBe("this farm does not support the profession of the character, Monk. It supports: Ranger");
  // crates/gw-sim and the wiki have words that only look like it
  expect(plain("both bottles")).toBe("both bottles");
});
