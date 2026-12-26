// Skill template codes, as the game shows and takes them. The same as crates/gw-json/src/template.rs.

export interface Template {
  /** Numbers of the game. */
  primary: number;
  /** 0 for none. */
  secondary: number;
  /** Attributes and their ranks, without runes. */
  attributes: [id: number, rank: number][];
  /** Eight, 0 for an empty place. */
  skills: number[];
}

const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PROFESSIONS = 10;
const SLOTS = 8;

/** Reads a template code, or throws why it is not one. */
export function readTemplate(code: string): Template {
  // Every character holds six bits, the lowest first, and so does every number
  const bits: number[] = [];
  for (const letter of code) {
    const value = LETTERS.indexOf(letter);
    if (value < 0) throw new Error(`"${letter}" cannot be part of a template code`);
    for (let bit = 0; bit < 6; bit++) bits.push((value >> bit) & 1);
  }
  let next = 0;
  const take = (count: number) => {
    if (next + count > bits.length) throw new Error("The end of the template code is missing");
    let number = 0;
    for (let bit = 0; bit < count; bit++) number |= bits[next++]! << bit;
    return number;
  };
  if (take(4) !== 14) throw new Error("This is not the code of a skill template");
  take(4); // the version
  const ofProfession = take(2) * 2 + 4;
  const primary = take(ofProfession);
  const secondary = take(ofProfession);
  if (primary === 0) throw new Error("The template code has no profession");
  if (Math.max(primary, secondary) > PROFESSIONS) throw new Error("The template code has a profession that does not exist");
  const count = take(4);
  const ofAttribute = take(4) + 4;
  const attributes: Template["attributes"] = [];
  for (let at = 0; at < count; at++) attributes.push([take(ofAttribute), take(4)]);
  const ofSkill = take(4) + 8;
  const skills = Array.from({ length: SLOTS }, () => take(ofSkill));
  return { primary, secondary, attributes, skills };
}

/** The code of a template, as the game writes it. */
export function writeTemplate({ primary, secondary, attributes, skills }: Template): string {
  const bits: number[] = [];
  const put = (count: number, number: number) => {
    for (let bit = 0; bit < count; bit++) bits.push((number >> bit) & 1);
  };
  /** How many bits the largest number needs, but not fewer than the sizes can say. */
  const size = (largest: number, least: number) => Math.max(32 - Math.clz32(largest), least);
  put(4, 14);
  put(4, 0);
  put(2, 0); // All professions fit into 4 bits
  put(4, primary);
  put(4, secondary);
  // The game sorts them by number
  const own = attributes.filter(([, rank]) => rank > 0).sort(([a], [b]) => a - b);
  const ofAttribute = size(Math.max(0, ...own.map(([id]) => id)), 4);
  put(4, own.length);
  put(4, ofAttribute - 4);
  for (const [id, rank] of own) {
    put(ofAttribute, id);
    put(4, rank);
  }
  const all = Array.from({ length: SLOTS }, (_, slot) => skills[slot] ?? 0);
  const ofSkill = size(Math.max(...all), 8);
  put(4, ofSkill - 8);
  for (const skill of all) put(ofSkill, skill);
  let code = "";
  for (let at = 0; at < bits.length; at += 6) {
    code += LETTERS[bits.slice(at, at + 6).reduce((sum, bit, place) => sum | (bit << place), 0)];
  }
  return code;
}
