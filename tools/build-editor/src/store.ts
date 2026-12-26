// Teams that stay in this browser, and links that carry one.

import type { Basics } from "./facts";
import { readTeam, type Team } from "./team";

const OPEN = "build-editor.open";
const SAVED = "build-editor.saved";

function read(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null");
  } catch {
    return null;
  }
}

function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Without a place to keep it, the page still works until it is closed
  }
}

export const lastTeam = (basics: Basics) => readTeam(basics, read(OPEN));
export const keepOpen = (team: Team) => write(OPEN, team);

export function savedTeams(basics: Basics): Team[] {
  const all = read(SAVED);
  return Array.isArray(all) ? all.map((it) => readTeam(basics, it)).filter((it) => it !== null) : [];
}

/** One with the same name is replaced. */
export function saveTeam(basics: Basics, team: Team): Team[] {
  const others = savedTeams(basics).filter((it) => it.name !== team.name);
  const all = [...others, team].sort((a, b) => a.name.localeCompare(b.name));
  write(SAVED, all);
  return all;
}

export function forgetTeam(basics: Basics, name: string): Team[] {
  const all = savedTeams(basics).filter((it) => it.name !== name);
  write(SAVED, all);
  return all;
}

async function through(bytes: Uint8Array<ArrayBuffer>, by: CompressionStream | DecompressionStream) {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(by)).arrayBuffer());
}

/** The part of a link after `#team=`. */
export async function packed(team: Team): Promise<string> {
  const bytes = await through(new TextEncoder().encode(JSON.stringify(team)), new CompressionStream("deflate-raw"));
  const letters = Array.from(bytes, (byte) => String.fromCharCode(byte)).join("");
  return btoa(letters).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

export async function unpacked(basics: Basics, code: string): Promise<Team | null> {
  try {
    const letters = atob(code.replaceAll("-", "+").replaceAll("_", "/"));
    const bytes = await through(Uint8Array.from(letters, (it) => it.charCodeAt(0)), new DecompressionStream("deflate-raw"));
    return readTeam(basics, JSON.parse(new TextDecoder().decode(bytes)));
  } catch {
    return null;
  }
}
