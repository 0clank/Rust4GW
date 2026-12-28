// The public API: anybody can ask it from any program or website, without an account. What there is to ask is in endpoints.ts.

import { createHash } from "node:crypto";
import { promisify } from "node:util";
import { gzip } from "node:zlib";
import { z } from "zod";
import type { Limit } from "../limits.ts";
import { ENDPOINTS, NotThere, type Endpoint, type Sources } from "./endpoints.ts";
import { FILES, openApi } from "./openapi.ts";

/** Where all of it is. If something changes so that programs of others would break, there is a second one beside it. */
export const API = "/api/v1";

const pack = promisify(gzip);
const HEADERS = { "access-control-allow-origin": "*", "access-control-expose-headers": "etag, retry-after", "x-content-type-options": "nosniff" };
/** Shorter answers do not get much smaller. */
const LEAST_PACKED = 1_000;

function problem(status: number, error: string, more: Record<string, string> = {}): Response {
  return Response.json({ error }, { status, headers: { ...HEADERS, "cache-control": "no-store", ...more } });
}

async function answer(content: unknown, request: Request): Promise<Response> {
  const text = JSON.stringify(content);
  const tag = `"${createHash("sha256").update(text).digest("base64url").slice(0, 27)}"`;
  const headers: Record<string, string> = { ...HEADERS, etag: tag, "cache-control": "public, max-age=300", "content-type": "application/json; charset=utf-8", vary: "accept-encoding" };
  if (request.headers.get("if-none-match")?.includes(tag)) return new Response(null, { status: 304, headers });
  if (text.length < LEAST_PACKED || !/\bgzip\b/.test(request.headers.get("accept-encoding") ?? "")) return new Response(text, { headers });
  return new Response(new Uint8Array(await pack(text)), { headers: { ...headers, "content-encoding": "gzip" } });
}

/** `/maps/{map}/foes` and what stands for `{map}` in the address, or `null`. */
function match(path: string): { endpoint: Endpoint; key: string } | null {
  const parts = path.split("/");
  for (const endpoint of ENDPOINTS) {
    const wanted = endpoint.path.split("/");
    if (wanted.length !== parts.length) continue;
    if (wanted.every((it, at) => it.startsWith("{") || it === parts[at])) return { endpoint, key: parts[wanted.findIndex((it) => it.startsWith("{"))] ?? "" };
  }
  return null;
}

/** What is wrong with the first thing that somebody has asked, in words. */
function whyNot({ issues: [first] }: z.ZodError, { query, path }: Endpoint): string {
  if (first?.code === "unrecognized_keys") {
    const known = Object.keys(query.shape);
    return `${path} does not know "${first.keys[0]}". ${known.length > 0 ? `It knows ${known.join(", ")}.` : "There is nothing to choose here."}`;
  }
  return `"${first?.path.join(".")}" is not right: ${first?.message}`;
}

export interface Around extends Sources {
  database: (name: "world" | "ground", request: Request) => Promise<Response>;
  /** Who asks, to know how often they do. */
  who: string;
  /** Counts what was asked for, such as `foes`. */
  count: (what: string) => void;
  asking: Limit;
  /** The databases are large. */
  loading: Limit;
}

/** `path` is what comes after `/api/v1`. */
export async function answerApi(request: Request, path: string, around: Around): Promise<Response> {
  if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: { ...HEADERS, "access-control-allow-methods": "GET, HEAD, OPTIONS", "access-control-allow-headers": "*", "access-control-max-age": "86400" } });
  if (request.method !== "GET" && request.method !== "HEAD") return problem(405, "One can only read here, with GET.", { allow: "GET, HEAD, OPTIONS" });
  const { who, count } = around;
  if (!around.asking.allows(who)) return problem(429, "That was too often. Wait ten minutes, or load a whole database: /databases/world.db", { "retry-after": "600" });
  const { origin, searchParams } = new URL(request.url);
  const home = `${origin}${API}`;
  const clean = path.replace(/\/+$/, "");

  if (clean === "") {
    return answer({ about: `The game data behind ${origin}, for everybody and without an account.`, documentation: `${origin}/api`, openapi: `${home}/openapi.json`, endpoints: Object.fromEntries(ENDPOINTS.map((it) => [it.path, it.what])), files: FILES }, request);
  }
  if (clean === "/openapi.json") return answer(openApi(home), request);
  const file = /^\/databases\/(world|ground)\.db$/.exec(clean)?.[1] as "world" | "ground" | undefined;
  if (file) {
    // Whoever has it already gets a short answer
    if (!request.headers.has("if-none-match") && !around.loading.allows(who)) return problem(429, "That was too often. Wait an hour.", { "retry-after": "3600" });
    count("databases");
    const answer = await around.database(file, request);
    for (const [name, value] of Object.entries(HEADERS)) answer.headers.set(name, value);
    answer.headers.set("content-disposition", `attachment; filename="${file}.db"`);
    return answer;
  }

  let decoded: string;
  try {
    decoded = decodeURIComponent(clean);
  } catch {
    return problem(400, "This address cannot be read.");
  }
  const found = match(decoded);
  if (!found) return problem(404, `There is no ${decoded.slice(0, 100)}. All that there is: ${home}`);
  const { endpoint, key } = found;
  count(endpoint.path.split("/")[1]!);
  const query = endpoint.query.safeParse(Object.fromEntries(searchParams));
  if (!query.success) return problem(400, whyNot(query.error, endpoint));
  try {
    const all = await endpoint.answer({ from: around, origin }, key, query.data as never);
    return await answer(endpoint.isList ? partOf(all as unknown[], query.data as { offset: number; limit: number }, request.url) : all, request);
  } catch (error) {
    if (error instanceof NotThere) return problem(404, error.message);
    console.error(`${API}${decoded}:`, error);
    return problem(500, "Something went wrong here. Try it again later.");
  }
}

function partOf(all: unknown[], { offset, limit }: { offset: number; limit: number }, address: string) {
  const next = new URL(address);
  next.searchParams.set("offset", String(offset + limit));
  return { total: all.length, offset, limit, next: offset + limit < all.length ? next.href : null, data: all.slice(offset, offset + limit) };
}
