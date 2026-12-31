// How the regions of the game look on the stage. The colors are chosen for this page: the database has none.

import type { Side } from "./cast";
import type { Triple } from "./land";

export interface Look {
  /** Where one can walk, beside it, and where it is steep. */
  ground: Triple;
  wild: Triple;
  rock: Triple;
  /** The line between where one can walk and where not. */
  edge: Triple;
  wall: Triple;
  roof: Triple;
  trim: Triple;
  sun: Triple;
  sky: Triple;
  /** Light from below. */
  bounce: Triple;
  /** Around the stage. */
  fog: Triple;
}

/** "#aabbcc", as the light sees it. */
export function lightOf(color: string): Triple {
  const all = Number.parseInt(color.slice(1), 16);
  return [(all >> 16) & 255, (all >> 8) & 255, all & 255].map((it) => (it / 255) ** 2.2) as Triple;
}

const look = (ground: string, wild: string, rock: string, wall: string, roof: string, trim: string, sun: string, sky: string, fog: string, strong = 2.05): Look => ({
  ground: lightOf(ground), wild: lightOf(wild), rock: lightOf(rock), edge: lightOf("#f1e3c0"), wall: lightOf(wall), roof: lightOf(roof), trim: lightOf(trim),
  sun: lightOf(sun).map((it) => it * strong) as Triple,
  sky: lightOf(sky).map((it) => it * 1.05) as Triple,
  bounce: lightOf(ground).map((it) => it * 0.4 + 0.03) as Triple,
  fog: lightOf(fog),
});

const LOOKS: Record<string, Look> = {
  "Kaineng City": look("#9c8a6e", "#4c4a4d", "#5f5a58", "#8a6248", "#566a70", "#d8b27c", "#ffd9a6", "#7f95b8", "#171a24"),
  "Shing Jea Island": look("#a39a68", "#5f7d47", "#7d7a6c", "#8d6a4c", "#8c4a3c", "#e2c58f", "#ffe6b8", "#8fb0cf", "#151d20"),
  "Echovald Forest": look("#7d7358", "#3d4a36", "#5b5449", "#6d5e4c", "#4c5a45", "#b9ab84", "#ffd4a0", "#6f8f86", "#10180f"),
  "The Jade Sea": look("#8fc4ae", "#4f9c8c", "#76b7a7", "#5e8f8a", "#7d8f86", "#dff5e4", "#f4ffe6", "#8fd0d6", "#0d1f22", 1.8),
  "Ascalon": look("#a5835a", "#7a5a40", "#6c5a4d", "#8c7d6c", "#7d5a48", "#d9c29b", "#ffcf9a", "#9a93a6", "#1f1613"),
  "Ascalon (pre-Searing)": look("#a89a62", "#5e8c42", "#83806f", "#a08d74", "#8a5a3f", "#efe0b8", "#ffeec4", "#93b8df", "#16201a"),
  "Northern Shiverpeaks": look("#c9d3dd", "#e3e9ee", "#7f8794", "#7e6a58", "#dfe6ec", "#f3f7fa", "#fff0d8", "#9ab6dc", "#141b28", 1.5),
  "Southern Shiverpeaks": look("#bfcad8", "#dde5ee", "#77808f", "#77675a", "#d8e0ea", "#f0f5fa", "#ffe9cf", "#93b0da", "#121927", 1.5),
  "Far Shiverpeaks": look("#c3ced9", "#e4ebf1", "#76808e", "#80684f", "#dbe3ea", "#f2f6fa", "#ffeed6", "#96b8e0", "#121b29", 1.5),
  "Kryta": look("#a8955f", "#5d8246", "#80765f", "#94805f", "#8d6a45", "#e5d3a2", "#ffe5b0", "#8db4d0", "#141d1b"),
  "Maguuma Jungle": look("#8a8050", "#41663a", "#62624e", "#6f624a", "#4d6a40", "#c6c48e", "#fff0b4", "#7faa98", "#0f1a13"),
  "Crystal Desert": look("#d0ae74", "#c49c62", "#a87c54", "#b8986e", "#c7a878", "#f6e2b4", "#ffe3ac", "#a9b8d6", "#231a14", 1.75),
  "Ring of Fire Islands": look("#83695a", "#4a3c3b", "#3b3336", "#5e4d48", "#4a3f42", "#ff9c5a", "#ffb27a", "#8c7f98", "#1e100e"),
  "The Mists": look("#8a86ac", "#4d4a70", "#625e86", "#7b769c", "#6b678f", "#d8d2ff", "#e8dcff", "#8f8fd6", "#121024"),
  "The Battle Isles": look("#b3a06c", "#6b8b52", "#8a8168", "#9c8a6b", "#87634a", "#ecdcae", "#ffe9bd", "#8fb6d8", "#131c22"),
  "Istan": look("#b89c63", "#7d8a4a", "#92805f", "#a58d68", "#a0643f", "#f0dcaa", "#ffe4ac", "#8fb9d6", "#1a1b17"),
  "Kourna": look("#bd9a5c", "#97894a", "#94795a", "#a38760", "#8f5d3c", "#efd9a4", "#ffdca0", "#9db4cc", "#1d1812"),
  "Vabbi": look("#cfae78", "#8d9450", "#a88d68", "#d0b88e", "#a9794b", "#fff0c4", "#ffe8b8", "#97bcdc", "#1c1a18", 1.8),
  "The Desolation": look("#b9a486", "#a08c78", "#8c7a70", "#8f8274", "#9a8a7c", "#e0d3bb", "#fff0cf", "#a9a0b4", "#1c1719", 1.75),
  "Realm of Torment": look("#766884", "#443a52", "#554a5f", "#5d5068", "#6a5a72", "#d7a6e0", "#ffc6d0", "#8468a8", "#150d1c"),
  "Charr Homelands": look("#a08c5a", "#6c7d42", "#7b6f5a", "#84694e", "#6b5340", "#dec894", "#ffdda6", "#93aac4", "#171811"),
  "Tarnished Coast": look("#9a9060", "#4f7f45", "#74705a", "#80745a", "#5d7b4c", "#e0dba6", "#fff0be", "#87b8c4", "#111c19"),
  "Depths of Tyria": look("#7f8390", "#4b505e", "#5c6070", "#696c78", "#5a6170", "#b8d4e6", "#dbe8ff", "#7b93b8", "#0e121c", 1.75),
};
const ANY = LOOKS["The Battle Isles"]!;
export const lookOf = (region: string | null): Look => (region ? (LOOKS[region] ?? ANY) : ANY);

/** As the page writes them. `lightOf` makes light of them. */
export const SIDES: Record<Side, string> = { party: "#6fd6bb", ally: "#7fa8f0", foe: "#ff6b57", people: "#b9b0c9" };

/** The colors of the professions, a little stronger than those of look.css, because the sun takes some of it away. */
export const CLOTHS: Record<string, string> = {
  warrior: "#e0a526", ranger: "#7cc030", monk: "#6f9ff2", necromancer: "#1f9c66", mesmer: "#b04fd2",
  elementalist: "#e24a42", assassin: "#d93a80", ritualist: "#22b3aa", paragon: "#d9822a", dervish: "#7a70e0",
  nobody: "#8f8478",
};
export const clothOf = (profession: string | null | undefined) => CLOTHS[profession ?? "nobody"] ?? CLOTHS.nobody!;
