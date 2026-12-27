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
export const amount = (value: number) => written.format(value);

/** "1 foe" and "2,779 foes" */
export const count = (value: number, one: string, many = `${one}s`) => `${amount(value)} ${value === 1 ? one : many}`;
