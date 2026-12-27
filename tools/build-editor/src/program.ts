// Runs the simulation as WebAssembly, with the files that it reads: in the browser, and once on the server, which asks it for the maps.

import { ConsoleStdout, Directory, File, OpenFile, PreopenDirectory, WASI, type Inode } from "@bjorn3/browser_wasi_shim";

export interface Equipment {
  /** What tools/web-simulation/build.sh makes. */
  program: WebAssembly.Module;
  /** By their path in the folder of the repository. */
  files: Record<string, Uint8Array>;
}

type Exports = WebAssembly.Instance & { exports: { memory: WebAssembly.Memory; _start: () => unknown } };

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

/** Hands over each line that it prints. The answer is why it failed, or `null`. */
export async function run({ program, files }: Equipment, order: string[], hear: (line: string) => void): Promise<string | null> {
  let errors = "";
  const said = ConsoleStdout.lineBuffered((line) => hear(line));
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
