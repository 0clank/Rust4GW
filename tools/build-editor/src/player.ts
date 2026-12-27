// Plays runs in the browser, beside the page: the program that tools/web-simulation/build.sh makes, with the files that it reads. It has no thread
// of its own, so the page starts one of these for each run that plays at the same time.

import { ConsoleStdout, Directory, File, OpenFile, PreopenDirectory, WASI, type Inode } from "@bjorn3/browser_wasi_shim";

/** The first message to it. */
export interface Equipment {
  program: WebAssembly.Module;
  /** By their path in the folder of the repository. */
  files: Record<string, Uint8Array>;
}
/** Each later one: what `mcp simulate` is told. */
export type Order = string[];
/** A line that the program printed, or how it ended: with its error, or `null`. */
export type Told = { line: string } | { error: string | null };

type Exports = WebAssembly.Instance & { exports: { memory: WebAssembly.Memory; _start: () => unknown } };

let equipment: Equipment | null = null;

function folderOf(files: Equipment["files"]): Map<string, Inode> {
  const root = new Map<string, Inode>();
  for (const [path, bytes] of Object.entries(files)) {
    const parts = path.split("/");
    const name = parts.pop()!;
    let folder = root;
    for (const part of parts) {
      if (!folder.has(part)) folder.set(part, new Directory(new Map()));
      folder = (folder.get(part) as Directory).contents;
    }
    folder.set(name, new File(bytes));
  }
  return root;
}

const tell = (told: Told) => postMessage(told);

/** Why it failed, or `null`. */
async function play({ program, files }: Equipment, order: Order): Promise<string | null> {
  let errors = "";
  const said = ConsoleStdout.lineBuffered((line) => tell({ line }));
  const complained = ConsoleStdout.lineBuffered((line) => (errors += `${line}\n`));
  const nothing = new OpenFile(new File([]));
  const folder = new PreopenDirectory(".", folderOf(files));
  // Without the option it writes about each file that is opened, and that takes longer than the simulation
  const system = new WASI(["simulation", ...order], [], [nothing, said, complained, folder], { debug: false });
  const instance = await WebAssembly.instantiate(program, { wasi_snapshot_preview1: system.wasiImport });
  let why = "The simulation stopped without a word.";
  try {
    if (system.start(instance as Exports) === 0) return null;
  } catch (error) {
    // The program has failed, and has said more about it than the browser can
    why = error instanceof Error ? error.message : String(error);
  }
  return errors.replace(/^Error: /, "").trim() || why;
}

addEventListener("message", ({ data }: MessageEvent<Equipment | Order>) => {
  if (!Array.isArray(data)) {
    equipment = data;
    return;
  }
  if (!equipment) return tell({ error: "The simulation got no files." });
  play(equipment, data).then(
    (error) => tell({ error }),
    (error: unknown) => tell({ error: error instanceof Error ? error.message : String(error) }),
  );
});
