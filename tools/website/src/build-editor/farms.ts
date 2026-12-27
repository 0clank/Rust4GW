// Bots of farms, as mantids.json in bots/farms. The simulation plays the bot on its map, with the party that its file asks for. Everything of
// that party can be changed here.

import type { Farm, FarmMember, GameMap, Given } from "./facts";
import type { Game } from "./numbers";
import { memberFrom, type Hands } from "./presets";
import { withTemplate } from "./rules";
import { newTeam, type Member, type Team } from "./team";

/** What a bot calls any weapon for one hand. All recorded characters had a spear. */
const ONE_HANDED = "spear";
/** Nobody but a paragon or a warrior has the rank for a shield. It gives its upgrades without it as well. */
const ATTRIBUTE_OF_SHIELD = "Tactics";

type Item = NonNullable<FarmMember["gear"]>["items"][number];

const isOff = ({ item }: Item) => item === "shield" || item === "focus";

function handsOf(game: Game, item: Item): Hands {
  const name = item.item === "one-handed weapon" ? ONE_HANDED : item.item;
  const weapon = game.weapons.get(name);
  if (!weapon) throw new Error(`There is no weapon ${item.item}`);
  /** The upgrade that does only this, whatever happens. */
  const giving = (kind: "suffixes" | "inscriptions", what: string, amount: number | undefined, against?: string) => {
    if (!amount) return undefined;
    const does = (it: Given) => it.what === what && it.amount === amount && it.against === against && !it.onlyIf;
    const found = game.upgradesFor(weapon, kind).find((it) => it.gives.length === 1 && it.gives.every(does));
    if (!found) throw new Error(`Nothing gives a ${item.item} ${amount} ${what}`);
    return found.name;
  };
  const [type, armor] = Object.entries(item.armor_against ?? {})[0] ?? [];
  const suffix = giving("suffixes", "longer_enchantments", item.longer_enchantments);
  const inscription = giving("inscriptions", "energy", item.energy) ?? giving("inscriptions", "armor", armor, type?.replace(/ damage$/, ""));
  return {
    weapon: name,
    attribute: name === "shield" ? ATTRIBUTE_OF_SHIELD : (weapon.attributes[0]?.name ?? ""),
    ...(suffix ? { suffix } : {}),
    ...(inscription ? { inscription } : {}),
  };
}

function memberOf(game: Game, { hero, profession, build, gear }: FarmMember): Member {
  const main = gear?.items.find((it) => !isOff(it));
  const off = gear?.items.find(isOff);
  const dressed = memberFrom(game, {
    ...(hero ? { hero } : {}),
    profession,
    skills: [],
    points: {},
    ...(gear?.insignias ? { insignia: gear.insignias } : {}),
    ...(gear?.runes ? { runes: gear.runes } : {}),
    ...(main ? { main: handsOf(game, main) } : {}),
    ...(off ? { off: handsOf(game, off) } : {}),
  });
  const member = withTemplate(game, dressed, build);
  // What the runes do not reach of a rank comes from the headgear
  const { ranks } = game.numbers(newTeam(game.basics), member);
  const low = Object.entries(gear?.ranks ?? {}).find(([name, rank]) => (ranks[name]?.total ?? 0) < rank);
  return low && !hero ? { ...member, headgear: low[0] } : member;
}

/** The party of a farm, ready to play it. Throws if its file has something that is not in the game, which a test finds out. */
export function teamOfFarm(game: Game, place: Pick<GameMap, "id" | "name">, farm: Pick<Farm, "about" | "mode" | "party">): Team {
  return {
    ...newTeam(game.basics),
    name: place.name,
    notes: farm.about ?? "",
    members: farm.party.map((it) => memberOf(game, it)),
    map: place.id,
    farm: place.name,
    mode: farm.mode,
  };
}
