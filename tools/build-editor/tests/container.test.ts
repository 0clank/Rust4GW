import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { expect, test } from "vitest";
import { readTexts } from "../server/browser";

const home = resolve(import.meta.dirname, "../../..");

test("the container has all files of the repository that a simulation in the browser reads", async () => {
  const text = await readFile(resolve(home, "tools/build-editor/Dockerfile"), "utf8");
  // Only the last part is what runs in the end
  const last = text.slice(text.lastIndexOf("\nFROM "));
  const copied = [...last.matchAll(/^COPY (?!--)(\S+) (\S+)$/gm)].map(([, from, to]) => {
    expect(to).toBe(from);
    return from!;
  });
  const read = [...Object.keys(await readTexts(home)), "world/world.db", "world/ground.db", "world/props.db"];
  const missing = read.filter((path) => !copied.some((it) => path === it || path.startsWith(`${it}/`)));
  expect(missing).toEqual([]);
});
