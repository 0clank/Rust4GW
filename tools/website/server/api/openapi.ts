// The public API as OpenAPI, which other programs read to make a client of it: https://spec.openapis.org/oas/v3.1.1.html
// Our own page about the API is drawn from it as well: src/api/page.tsx

import { z } from "zod";
import { ENDPOINTS, type Endpoint } from "./endpoints.ts";

export const FILES = {
  "/databases/world.db": "Everything about foes, skills, items, NPCs, quests and maps, as an SQLite file",
  "/databases/ground.db": "The ground of each map with its heights, as an SQLite file",
};

const GROUPS: Record<Endpoint["group"] | "Files", string> = {
  Maps: "Maps with their ground, and where each foe stands",
  Foes: "What a foe can do, what it drops and where it is",
  Items: "Who drops something, and who takes it",
  NPCs: "Traders, collectors, henchmen and all others who are no foes",
  Pets: "Animals to tame",
  Quests: "Quests and missions: what to do, what one gets, and what comes next",
  Skills: "What a skill costs and does",
  Leaderboards: "The best teams in our simulation",
  Files: "Whole databases, for whoever wants more than the rest of the API has",
};

/** OpenAPI 3.1 has the same schemas as JSON Schema. */
function schemaOf(shape: z.ZodType) {
  const { $schema: _, ...schema } = z.toJSONSchema(shape, { io: "output" });
  return schema;
}

function parametersOf({ path, about, query, example }: Endpoint) {
  const name = /\{(\w+)\}/.exec(path)?.[1];
  const { properties = {} } = schemaOf(query);
  const examples = new URL(example, "http://localhost").searchParams;
  return [
    ...(name ? [{ name, in: "path", required: true, description: about, schema: { type: "string" }, example: example.split(/[/?]/)[path.split("/").indexOf(`{${name}}`)] }] : []),
    ...Object.entries(properties).map(([name, it]) => {
      const { description, ...schema } = it as { description?: string };
      return { name, in: "query", required: false, description, schema, ...(examples.has(name) ? { example: examples.get(name) } : {}) };
    }),
  ];
}

const problem = (description: string) => ({ description, content: { "application/json": { schema: { $ref: "#/components/schemas/Problem" } } } });
const TOO_OFTEN = { 429: problem("Too many requests in a short time. `retry-after` says how many seconds to wait") };

export function openApi(home: string) {
  const paths = ENDPOINTS.map((it) => [
    it.path,
    {
      get: {
        tags: [it.group],
        summary: it.what,
        operationId: it.path.replace(/[{}]/g, "").split("/").filter((part) => part !== "").join("_"),
        parameters: parametersOf(it),
        responses: {
          200: { description: "It worked", content: { "application/json": { schema: schemaOf(it.shape) } } },
          400: problem("A parameter is not right. The text says which one"),
          ...(it.path.includes("{") ? { 404: problem("There is nothing with this name") } : {}),
          ...TOO_OFTEN,
        },
        "x-example": it.example,
      },
    },
  ]);
  const files = Object.entries(FILES).map(([path, summary]) => [
    path,
    { get: { tags: ["Files"], summary, operationId: path.slice(1).replace(/\W/g, "_"), parameters: [], responses: { 200: { description: "The file", content: { "application/vnd.sqlite3": {} } }, ...TOO_OFTEN } } },
  ]);
  return {
    openapi: "3.1.1",
    info: {
      title: "Rust4GW",
      version: "1",
      description:
        "Data about the game Guild Wars: maps with their ground, foes, items, NPCs, pets, quests and skills. It is free, needs no account, and can be asked from any website. Most of it is from the Guild Wars Wiki, and places and numbers of foes are from our own recordings. If you show it, please say where it is from. Nothing about users of this website is in it.",
    },
    servers: [{ url: home }],
    tags: Object.entries(GROUPS).map(([name, description]) => ({ name, description })),
    paths: Object.fromEntries([...paths, ...files]) as Record<string, unknown>,
    components: { schemas: { Problem: { type: "object", properties: { error: { type: "string", description: "What went wrong, in words" } }, required: ["error"] } } },
  };
}
