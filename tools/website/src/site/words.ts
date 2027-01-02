// Small words that all pages share.

/** The classes with their letters, as the game writes them: W/Mo. */
export const LETTERS: Record<string, string> = {
  warrior: "W", ranger: "R", monk: "Mo", necromancer: "N", mesmer: "Me",
  elementalist: "E", assassin: "A", ritualist: "Rt", paragon: "P", dervish: "D",
};
export const CLASSES = Object.keys(LETTERS);

export const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

const written = new Intl.NumberFormat("en-US");
/** "2,779" */
/** What went wrong, in words. */
export const whyOf = (error: unknown) => plain(error instanceof Error ? error.message : String(error));

/** The simulation plays farms and drawn ways from the files of bots, and its errors say so. Nobody who reads them here has seen one. */
export const plain = (why: string) => why.replace(/\bbot(s?)\b/g, "farm$1");

export const amount = (value: number) => written.format(value);

/** "1 foe" and "2,779 foes" */
export const count = (value: number, one: string, many = `${one}s`) => `${amount(value)} ${value === 1 ? one : many}`;

/** "25:00", with hours only if there are some. */
export function clock(seconds: number): string {
  const all = Math.round(seconds);
  const [hours, minutes, rest] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  return `${hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}` : minutes}:${String(rest).padStart(2, "0")}`;
}
