// The loading screen of the map viewer. It looks like that of the other pages: site/loading.tsx

import { secondsLeft, sizeOf, wordsLeft, type Progress } from "../site/download";
import { NEEDS, STEPS } from "../site/needs";

export type Step = "page" | (typeof NEEDS)["map-viewer"][number];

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
    const list = make("ul", "loading-steps");
    for (const step of ["page", ...NEEDS["map-viewer"]] as const) {
      const row = make("li", "");
      const bar = make("i", "");
      const line = make("span", "loading-line");
      line.append(bar);
      const [size, time] = [make("span", "loading-size"), make("span", "loading-time")];
      row.append(make("span", "loading-check"), make("span", "loading-name", STEPS[step]), size, line, time);
      list.append(row);
      this.rows.set(step, { row, size, bar, time, began: 0 });
    }
    const box = make("div", "loading-box");
    // It is on the page already, so it does not fade in again
    box.style.animation = "none";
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
    row.row.className = "is-now is-unknown";
    row.time.textContent = "now";
    await new Promise<void>((done) => setTimeout(done, 20));
  }

  tell(step: Step, progress: Progress) {
    const row = this.rows.get(step);
    if (!row) return;
    this.files.set(step, progress);
    row.size.textContent = sizeOf(progress);
    row.row.classList.toggle("is-unknown", progress.total === null);
    if (progress.total !== null) row.bar.style.width = `${(100 * progress.done) / progress.total}%`;
    const left = secondsLeft([...this.files.values()], (performance.now() - this.began) / 1000);
    this.left.textContent = `${wordsLeft(left)}The next map opens at once.`;
  }

  /** `isThere` is false for a file that is missing. */
  finish(step: Step, isThere = true) {
    const row = this.rows.get(step);
    if (!row) return;
    row.row.className = isThere ? "is-done" : "is-missing";
    row.time.textContent = isThere ? `${((performance.now() - row.began) / 1000).toFixed(1)} s` : "missing";
    if (isThere) row.bar.style.width = "100%";
  }

  end() {
    this.place.hidden = true;
  }
}
