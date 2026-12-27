// Reads the gear from what a page of the PvX wiki says about it in its own words. Of several weapon sets it takes the first one that is
// not only for defence. The others are in sets.ts.

import type { Weapon } from "../../src/build-editor/facts";
import type { Game } from "../../src/build-editor/numbers";
import type { Hands, Wanted } from "../../src/build-editor/presets";
import { letters, withoutMarkup } from "./words";

export interface Character {
  profession: string;
  secondary: string | null;
  points: Record<string, number>;
  /** How many of the skills go by an attribute. */
  skills: Record<string, number>;
  /** By attributes: 1 for a minor rune, 2 for a major one and 3 for a superior one. */
  runes: Record<string, number>;
  headgear: string | null;
  /** Attributes that only a weapon can give this character. */
  lent: string[];
}

export type Gear = Pick<Wanted, "headgear" | "insignia" | "feet" | "runes" | "main" | "off">;

const PIECES = 5;
const SIZES = ["", "Minor", "Major", "Superior"];
/** In the order in which they are looked for. */
const OTHER_RUNES = ["Superior Absorption", "Clarity", "Restoration", "Recovery", "Purity", "Vitae", "Attunement"];
/** Only for one piece, and the pages say that it is not the chest or the legs. */
const FOR_ONE_PIECE = ["Bloodstained", "Stonefist"];

const MARTIAL = ["daggers", "scythe", "hammer", "axe", "sword", "spear", "shortbow", "flatbow", "longbow", "recurve bow", "hornbow", "bow"];

// https://wiki.guildwars.com/wiki/Caster_weapon, and each one by its page
export const wandOf = (attribute: string, suffix = "of Memory", inscription = "Aptitude not Attitude"): Hands => ({ weapon: "wand", attribute, suffix, inscription });
export const focusOf = (attribute: string, suffix = "of Aptitude", inscription = "Forget Me Not"): Hands => ({ weapon: "focus", attribute, suffix, inscription });
export const staffOf = (attribute: string, suffix: string): Hands => ({ weapon: "staff", attribute, prefix: "Adept", suffix, inscription: "Aptitude not Attitude" });

export function gearFrom(game: Game, text: string, own: Character): { gear: Gear; missing: string[] } {
  const missing: string[] = [];
  const lines = withoutMarkup(text)
    .replaceAll("defence", "defense")
    .split("\n")
    .map((line) => line.replace(/^[\s*:;#]+/, "").trim())
    .filter(Boolean);
  const { insignia, feet } = insigniasFrom(game, lines, own);
  if (!insignia) missing.push("no insignias");
  const { main, off } = weaponsFrom(game, lines, own);
  if (!main) missing.push("no weapon");
  for (const attribute of own.lent) {
    const of = game.facts.professions.find((it) => it.attributes.some((other) => other.name === attribute && other.isPrimary));
    if (!of) missing.push(`${attribute} is of another profession`);
    else if (main && main.suffix?.toLowerCase() !== `of the ${of.name}`) missing.push(`needs a weapon of the ${of.name}, and has ${main.suffix}`);
  }
  return {
    gear: {
      ...(own.headgear ? { headgear: own.headgear } : {}),
      ...(insignia ? { insignia } : {}),
      ...(feet ? { feet } : {}),
      runes: runesFrom(lines, own, missing),
      ...(main ? { main } : {}),
      ...(off ? { off } : {}),
    },
    missing,
  };
}

function insigniasFrom(game: Game, lines: string[], own: Character): { insignia?: string; feet?: string } {
  const about = lines.filter((it) => /insignia/i.test(it) || (/armou?r|^full|^\d+x? /i.test(it) && !/^rune|weapon|staff|wand/i.test(it)));
  const known = game.facts.upgrades.filter((it) => it.kind === "insignias" && (!it.profession || it.profession === own.profession));
  const found = about.flatMap((line) =>
    known
      .flatMap(({ name }) => {
        const at = line.search(new RegExp(`\\b${name.replace(/'s$/, "")}`, "i"));
        return at < 0 ? [] : [{ name, at }];
      })
      .sort((a, b) => a.at - b.at),
  );
  const names = found.map((it) => it.name);
  return { insignia: names.find((it) => !FOR_ONE_PIECE.includes(it)), feet: names.find((it) => FOR_ONE_PIECE.includes(it)) };
}

/** From the head down. The headgear has the rune of its attribute, because that of heroes goes by it. */
function runesFrom(lines: string[], own: Character, missing: string[]): string[] {
  const sorted = Object.entries(own.runes).sort(([a], [b]) => Number(b === own.headgear) - Number(a === own.headgear));
  const primary = sorted.map(([attribute, size]) => `${SIZES[Math.min(size, 3)]} ${attribute}`);
  const others: string[] = [];
  const text = lines.join("\n");
  if (/vigor/i.test(text)) others.push("Superior Vigor");
  let fills: string | null = null;
  const taken = new Set<string>();
  for (const line of lines.filter((it) => /rune|vitae|attunement|absorption/i.test(it) && !/insignia.*insignia/i.test(it))) {
    // Of what one can choose from, the first
    const first = line.split(/ or |\//)[0]!;
    for (const name of OTHER_RUNES) {
      if (name === "Superior Absorption" && own.profession !== "warrior") continue;
      const word = name.replace("Superior ", "");
      if (taken.has(name) || !new RegExp(`\\b${word}\\b(?! magic)`, "i").test(first)) continue;
      taken.add(name);
      const times = /(\d|two|three)(?:\s*[–-]\s*\d)?\s*x?\s*(?:runes?|vitae)/i.exec(first)?.[1]?.toLowerCase();
      if (times) others.push(...Array<string>({ two: 2, three: 3 }[times] ?? Number(times)).fill(name));
      else if (/runes/i.test(first)) fills = name;
      else others.push(name);
    }
  }
  while (fills && primary.length + others.length < PIECES) others.push(fills);
  const all = [...primary, ...others];
  if (all.length > PIECES) missing.push(`no place for ${all.slice(PIECES).join(", ")}`);
  if (all.length < PIECES) missing.push(`${PIECES - all.length} pieces without a rune`);
  return all.slice(0, PIECES);
}

function weaponsFrom(game: Game, lines: string[], own: Character): { main?: Hands; off?: Hands } {
  const attributes = [own.profession, ...(own.secondary ? [own.secondary] : [])].flatMap((it) =>
    game.profession(it).attributes.map((attribute) => attribute.name),
  );
  const ofCasters = game.usualAttributesFor(game.weapons.get("wand")!);
  const best = (all: string[]) => all.filter((it) => own.points[it]).sort((a, b) => own.points[b]! - own.points[a]!)[0];
  /** The one of most skills, because wands, staves and focus items make only those of their attribute faster. */
  const mostUsed = (all: string[]) => best(all.filter((it) => own.skills[it] === Math.max(...all.map((other) => own.skills[other] ?? 0)))) ?? best(all);
  /** "Domination Magic wand", "fire magic", "Death staff" */
  const attributeIn = (text: string): string | undefined => {
    const named = attributes.map((name) => ({ name, at: letters(text).search(letters(name).replace(/(magic|prayers)$/, "")) }));
    const usual = named.filter((it) => it.at >= 0 && ofCasters.includes(it.name)).sort((a, b) => a.at - b.at);
    return (usual.find((it) => own.points[it.name]) ?? usual[0])?.name ?? mostUsed(ofCasters.filter((it) => attributes.includes(it)));
  };
  const upgradeIn = (text: string, kind: "prefixes" | "suffixes" | "inscriptions", weapon: string): string | undefined => {
    const spelled = letters(text.replace(/honou?r|of honor/gi, "honor").replace(/strength of honor/i, "strength and honor"));
    const { kind: type } = game.weapons.get(weapon)!;
    return game
      .upgradesFor(game.weapons.get(weapon)!, kind)
      .map(({ name }) => ({ name, at: findUpgrade(spelled, name, kind, text) }))
      .filter((it) => it.at >= 0 && type !== "")
      .sort((a, b) => a.at - b.at)[0]?.name;
  };

  const usable = lines.filter((it) => !/^(shield set|spear and shield set|defensive|any (flat|long|staff)|a shield set|.{0,12}optional|high|a? ?long|flat|longbow)/i.test(it) && !/^if |replace|for pulling|for luring/i.test(it));
  for (const [index, line] of usable.entries()) {
    const set = /(4\d|20) ?%?\s*\/\s*(4\d|20) ?%?(?:\s*\/\s*(20|1|\+5))?/.exec(line);
    const attribute = attributeIn(line);
    if (set && attribute && !/focus/i.test(line)) {
      if (!set[3]) return { main: wandOf(attribute), off: focusOf(attribute) };
      return { main: staffOf(attribute, set[3] === "1" ? "of Mastery" : set[3] === "20" ? "of Enchanting" : (upgradeIn(line, "suffixes", "staff") ?? "of Mastery")) };
    }
    if (/(magic|prayers) set/i.test(line) && attribute) return { main: wandOf(attribute), off: focusOf(attribute) };
    if (/\bwand\b/i.test(line) && attribute) {
      const wand = wandOf(attribute, upgradeIn(line, "suffixes", "wand"), upgradeIn(line, "inscriptions", "wand"));
      const beside = [line.slice(line.search(/wand/i)), ...usable.slice(index + 1)].find((it) => /focus/i.test(it));
      if (!beside) return { main: wand };
      const about = beside.slice(Math.max(0, beside.search(/20\/20|"|\+|\w+ (magic|prayers|power|favor)? ?focus/i)));
      return { main: wand, off: focusOf(attributeIn(about) ?? attribute, upgradeIn(about, "suffixes", "focus"), upgradeIn(about, "inscriptions", "focus")) };
    }
    const kinds = MARTIAL.filter((it) => new RegExp(`\\b${it}s?\\b`, "i").test(line));
    const isStaff = /\bstaff\b/i.test(line) && !/staff.*staff/i.test(line);
    if (kinds.length > 0 && !/^\w* ?shield/i.test(line)) {
      const ranked = kinds.map((it) => (it === "bow" ? "recurve bow" : it)).map((it) => game.weapons.get(it)!);
      const usual = (it: Weapon) => game.usualAttributesFor(it)[0]!;
      const chosen = ranked.find((it) => own.points[usual(it)]) ?? ranked[0]!;
      const other = /anniversary/i.test(line) ? game.attributesFor(chosen)[1] : undefined;
      const main: Hands = { weapon: chosen.name, attribute: other ?? usual(chosen) };
      const [prefix, suffix, inscription] = (["prefixes", "suffixes", "inscriptions"] as const).map((kind) => upgradeIn(kind === "inscriptions" ? line : line.replace(/shield.*$/i, ""), kind, chosen.name));
      Object.assign(main, { ...(prefix && { prefix }), ...(suffix && { suffix }), ...(inscription && { inscription }) });
      if (!inscription && /15\s*%?\s*[\^>]/.test(line)) main.inscription = "Strength and Honor";
      if (chosen.hands > 1) return { main };
      const beside = [line.replace(/^.*?(?=[\w"' ]*shield)/i, ""), ...lines.slice(lines.indexOf(line) + 1)].find((it) => /\bshield\b/i.test(it) && !/set/i.test(it.slice(0, 12)));
      if (!beside) {
        const focus = usable.slice(index + 1).find((it) => /^[\w ]*focus/i.test(it));
        const goesBy = focus && attributeIn(focus);
        return goesBy ? { main, off: focusOf(goesBy, upgradeIn(focus, "suffixes", "focus"), upgradeIn(focus, "inscriptions", "focus")) } : { main };
      }
      const shield = game.weapons.get("shield")!;
      // Not the strength of "Strength and Honor"
      const ofShields = game.usualAttributesFor(shield);
      const wanted = ofShields.find((it) => new RegExp(`${it}(?! and)[\\w ]*shield`, "i").test(beside)) ?? best(ofShields);
      const [ofShield, inscribed] = (["suffixes", "inscriptions"] as const).map((kind) => upgradeIn(beside, kind, shield.name));
      return { main, off: { weapon: "shield", attribute: wanted ?? "Tactics", ...(ofShield && { suffix: ofShield }), ...(inscribed && { inscription: inscribed }) } };
    }
    if (isStaff && attribute) {
      const [prefix, suffix, inscription] = (["prefixes", "suffixes", "inscriptions"] as const).map((kind) => upgradeIn(line, kind, "staff"));
      return { main: { weapon: "staff", attribute, ...(prefix && { prefix }), ...(suffix && { suffix }), ...(inscription && { inscription }) } };
    }
  }
  return {};
}

function findUpgrade(spelled: string, name: string, kind: string, text: string): number {
  if (kind === "inscriptions") return spelled.indexOf(letters(name));
  // "of defense", and also "of defense/fortitude/the assassin"
  const word = name.replace(/^of (the )?/, "");
  const found = new RegExp(kind === "suffixes" ? `\\bof [^"]*?\\b${word}\\b` : `\\b${word}\\b`, "i").exec(text);
  return found ? found.index + found[0].length - word.length : -1;
}
