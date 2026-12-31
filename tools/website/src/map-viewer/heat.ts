// The heatmaps of the map viewer: where teams die, where fights take long and where loot lies.

import type { Mode } from "../build-editor/team";
import { putHeatBox, type Shown } from "../heat/box";
import { Heat, peaksOf, SOURCES, unpacked, WHATS, type HeatOfMap, type Source, type Spots, type What } from "../heat/heat";
import type { Paint } from "../cinema/theatre";
import { paintOf } from "../heat/paint";
import { inRuns, wordsOf } from "../heat/words";
import { setAddress } from "../site/now";
import type { RecordedSpot } from "./world";

/** What there is of a map, in both modes. */
type All = Record<Mode, Record<Source, Partial<Record<What, Spots>>>>;

/** How they are called in the database. */
const OF: Record<What, string[]> = { deaths: ["death"], fights: ["fight"], loot: ["coins", "white", "blue", "purple", "gold", "green"] };
const PEAKS = 5;

export interface Peak {
  x: number;
  y: number;
  words: string;
}

/** Sorts what the recorded runs of a map left behind. */
export function recordedOf(all: readonly RecordedSpot[]): Record<Mode, Partial<Record<What, Spots>>> {
  const of = (hard: boolean) => {
    const own = all.filter((spot) => spot.hard === hard);
    const found: Partial<Record<What, Spots>> = {};
    for (const what of WHATS) {
      const some = own.filter((spot) => OF[what].includes(spot.what));
      // Loot is only in newer recordings. A run in which nobody died counts for the deaths, too
      const runs = new Set((what === "deaths" ? own : some).map(({ stay }) => stay)).size;
      const scale = what === "fights" ? 1_000 : 1;
      if (runs > 0) found[what] = { runs, spots: some.map(({ x, y, amount, stay }) => ({ x, y, amount: amount / scale, run: stay })) };
    }
    return found;
  };
  return { normal: of(false), hard: of(true) };
}

const files = import.meta.glob<{ default: unknown }>("../measured/heat/*.json");
/** Of the known teams in the simulation, by the part of the address of the map. */
export async function simulatedOn(slug: string | undefined): Promise<Record<Mode, Partial<Record<What, Spots>>>> {
  const file = slug === undefined ? undefined : files[`../measured/heat/${slug}.json`];
  const all = file ? ((await file()).default as HeatOfMap) : {};
  const of = (mode: Mode): Partial<Record<What, Spots>> => {
    const own = all[mode];
    return own ? unpacked(own) : {};
  };
  return { normal: of("normal"), hard: of("hard") };
}

export class Heatmaps {
  private readonly put: ReturnType<typeof putHeatBox>;
  private shown: Shown;
  private all: All | null = null;
  private heat: Heat | null = null;
  /** Counts the maps, so that the file of an earlier one comes too late. */
  private opened = 0;

  constructor(place: HTMLElement, private mode: Mode, private readonly changed: (paint: Paint | null) => void) {
    this.put = putHeatBox(place);
    const asked = new URLSearchParams(location.search);
    this.shown = {
      what: WHATS.find((it) => it === asked.get("heat")) ?? null,
      from: SOURCES.find((it) => it === asked.get("from")) ?? "simulated",
    };
  }

  /** For another map. A continent has nothing of both. */
  async show(spots: readonly RecordedSpot[], slug: string | undefined) {
    const opened = ++this.opened;
    this.all = null;
    this.draw();
    // Without the file there are still the recorded runs
    const simulated = await simulatedOn(slug).catch(() => ({ normal: {}, hard: {} }));
    if (opened !== this.opened) return;
    const recorded = recordedOf(spots);
    const of = (mode: Mode) => ({ simulated: simulated[mode], recorded: recorded[mode] });
    this.all = { normal: of("normal"), hard: of("hard") };
    this.draw();
  }

  setMode(mode: Mode) {
    this.mode = mode;
    this.draw();
  }

  /** What the heatmap says about a place, or nothing if there is none. */
  wordsAt(x: number, y: number): string | null {
    const { what } = this.shown;
    return what && this.heat ? wordsOf(what, this.heat.at(x, y)) : null;
  }

  /** The hottest places. */
  peaks(): { what: What; places: Peak[] } | null {
    const { heat, shown: { what } } = this;
    if (!what || !heat) return null;
    // Time and loot are there in nearly every run. Deaths can all be from one that went badly
    const often = (x: number, y: number) => (what === "deaths" ? inRuns(heat.runsAt(x, y), heat.runs) : null);
    return { what, places: peaksOf(heat, PEAKS).map(({ x, y, amount }) => ({ x, y, words: [wordsOf(what, amount), often(x, y)].filter((it) => it !== null).join(", ") })) };
  }

  private of = (what: What, from: Source): Spots | null => this.all?.[this.mode][from][what] ?? null;

  private draw() {
    const { all } = this;
    const hasAny = all !== null && Object.values(all).some((mode) => SOURCES.some((it) => Object.keys(mode[it]).length > 0));
    const { what } = this.shown;
    // Where only one of the two knows something, that one is shown
    const other = this.shown.from === "simulated" ? "recorded" : "simulated";
    const from = what && !this.of(what, this.shown.from) && this.of(what, other) ? other : this.shown.from;
    const spots = what && this.of(what, from);
    this.heat = spots && spots.spots.length > 0 ? new Heat(spots) : null;
    const choose = (shown: Shown) => {
      this.shown = shown;
      setAddress({ heat: shown.what, from: shown.what && shown.from === "recorded" ? "recorded" : null });
      this.draw();
    };
    this.put(hasAny ? { shown: { what, from }, mode: this.mode, of: this.of, heat: this.heat, choose } : null);
    this.changed(what && this.heat ? paintOf(this.heat, what) : null);
  }
}
