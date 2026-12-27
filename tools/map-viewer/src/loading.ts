// Fetches the databases and tells how far that is.

export interface Progress {
  done: number;
  /** Null if the server does not say it */
  total: number | null;
}

/** Null if there is no such file. */
export async function download(url: string, told: (progress: Progress) => void, signal?: AbortSignal): Promise<Uint8Array | null> {
  const answer = await fetch(url, signal ? { signal } : {});
  if (!answer.ok) return null;
  // A packed file is longer than it says
  const isPacked = answer.headers.has("content-encoding");
  const length = Number(answer.headers.get("content-length"));
  const total = !isPacked && length > 0 ? length : null;
  told({ done: 0, total });
  if (!answer.body) return new Uint8Array(await answer.arrayBuffer());
  const parts: Uint8Array[] = [];
  let done = 0;
  for (const reader = answer.body.getReader(); ; ) {
    const part = await reader.read();
    if (part.done) break;
    parts.push(part.value);
    done += part.value.length;
    told({ done, total });
  }
  const all = new Uint8Array(done);
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return all;
}

/** Such as `14.0 of 22.5 MB`. */
export function sizeOf({ done, total }: Progress): string {
  const mega = (bytes: number) => (bytes / 1e6).toFixed(1);
  return total === null ? `${mega(done)} MB` : `${mega(done)} of ${mega(total)} MB`;
}

/** Seconds that the rest takes at the speed so far. Null as long as nobody can tell. */
export function secondsLeft(all: readonly Progress[], seconds: number): number | null {
  if (all.some(({ total }) => total === null)) return null;
  const done = all.reduce((sum, one) => sum + one.done, 0);
  const total = all.reduce((sum, one) => sum + (one.total ?? 0), 0);
  // The first moments say little
  return seconds < 0.5 || done === 0 ? null : Math.ceil((seconds * (total - done)) / done);
}

export type Step = "world" | "ground" | "unpack" | "draw";

const NAMES: [Step, string][] = [
  ["world", "Foes, NPCs and quests"],
  ["ground", "Ground of all maps"],
  ["unpack", "Unpack them"],
  ["draw", "Draw the map"],
];

/** The list of steps that is shown until the first map is there. */
export class Loading {
  private readonly rows = new Map<Step, { row: HTMLElement; size: HTMLElement; bar: HTMLElement; time: HTMLElement; began: number }>();
  private readonly files = new Map<Step, Progress>();
  private readonly left = document.createElement("p");
  private began = 0;

  constructor(private readonly place: HTMLElement) {}

  /** `title` is the map it opens, if that is known. */
  begin(title: string | null) {
    this.rows.clear();
    this.files.clear();
    this.began = performance.now();
    const make = (tag: string, name: string, text = "") => {
      const made = document.createElement(tag);
      made.className = name;
      made.textContent = text;
      return made;
    };
    const list = make("ul", "steps");
    for (const [step, name] of NAMES) {
      const row = make("li", "");
      const bar = make("i", "");
      const line = make("span", "line");
      line.append(bar);
      const [size, time] = [make("span", "size"), make("span", "time")];
      row.append(make("span", "check"), make("span", "name", name), size, line, time);
      list.append(row);
      this.rows.set(step, { row, size, bar, time, began: 0 });
    }
    const box = make("div", "box");
    this.left.textContent = "The next map opens at once.";
    box.append(make("h2", "", title ? `Opening ${title}` : "Opening the maps"), list, this.left);
    this.place.replaceChildren(box);
    this.place.hidden = false;
  }

  /** Marks a step as the one that is running, and lets the browser show that before the work holds it up. */
  async start(step: Step) {
    const row = this.rows.get(step);
    if (!row || this.place.hidden) return;
    row.began = performance.now();
    row.row.className = "now";
    row.time.textContent = "now";
    await new Promise<void>((done) => setTimeout(done, 20));
  }

  tell(step: Step, progress: Progress) {
    const row = this.rows.get(step);
    if (!row) return;
    this.files.set(step, progress);
    row.size.textContent = sizeOf(progress);
    row.row.classList.toggle("unknown", progress.total === null);
    if (progress.total !== null) row.bar.style.width = `${(100 * progress.done) / progress.total}%`;
    const left = secondsLeft([...this.files.values()], (performance.now() - this.began) / 1000);
    if (left !== null && left > 0) this.left.textContent = `About ${left} second${left === 1 ? "" : "s"} left. The next map opens at once.`;
  }

  /** `isThere` is false for a file that is missing. */
  finish(step: Step, isThere = true) {
    const row = this.rows.get(step);
    if (!row) return;
    row.row.className = isThere ? "done" : "missing";
    row.time.textContent = isThere ? `${((performance.now() - row.began) / 1000).toFixed(1)} s` : "missing";
    if (isThere) row.bar.style.width = "100%";
  }

  end() {
    this.place.hidden = true;
  }
}
