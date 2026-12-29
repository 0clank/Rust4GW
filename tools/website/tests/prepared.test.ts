import { mkdtemp, readdir, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";
import { putInto } from "../server/prepared";

// The container makes the files as root, and its server is another user that can write nothing. Windows has no such rights
test.skipIf(process.platform === "win32")("every user can read the files that were made", async () => {
  const home = await mkdtemp(join(tmpdir(), "prepared-test-"));
  const folder = join(home, "prepared");
  await putInto(folder, new Map([["maps", { maps: [] }]]), "old");
  await putInto(folder, new Map([["foes", { foes: [] }]]), "new");
  expect(await readdir(home)).toEqual(["prepared"]);
  expect((await readdir(folder)).toSorted()).toEqual(["foes.json.gz", "from.txt"]);
  expect((await stat(folder)).mode & 0o777).toBe(0o755);
  for (const name of await readdir(folder)) expect((await stat(join(folder, name))).mode & 0o444).toBe(0o444);
  await rm(home, { recursive: true });
});
