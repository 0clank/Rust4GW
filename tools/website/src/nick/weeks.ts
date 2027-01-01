// What Nicholas the Traveler wants and where he stands, week by week: https://wiki.guildwars.com/wiki/Nicholas_the_Traveler/Cycle
// GWToolbox has the same items, amounts and maps: GWToolboxdll/Windows/DailyQuestsWindow.cpp, nicholas_cycles

const WEEK = 7 * 24 * 3_600_000;
/** The Monday of the first one below. He moves on every Monday at 15:00 UTC, in summer as well. */
const FROM = Date.parse("2024-07-08T15:00:00Z");
/** For each account in each week. */
export const MOST_GIFTS = 5;

export interface Wish {
  /** Its number below. */
  at: number;
  item: string;
  /** For one gift. */
  amount: number;
  /** The name of the map in the wiki. */
  map: string;
}

/** The item, how many of it make a gift, and the map. After the last one he begins again. */
const LIST = [
  "Roaring Ether Heart|1|The Mirror of Lyss",
  "Leathery Claw|3|Ascalon Foothills",
  "Azure Crest|1|Unwaking Waters",
  "Jotun Pelt|1|Bjora Marches",
  "Heket Tongue|2|Dejarin Estate",
  "Mountain Troll Tusk|5|Talus Chute",
  "Vial of Ink|3|Shenzun Tunnels",
  "Kournan Pendant|3|Gandara, the Moon Fortress",
  "Singed Gargoyle Skull|3|Diessa Lowlands",
  "Dredge Incisor|3|Melandru's Hope",
  "Stone Summit Badge|3|Tasca's Demise",
  "Krait Skin|3|Arbor Bay",
  "Inscribed Shard|2|Joko's Domain",
  "Feathered Scalp|3|Sunqua Vale",
  "Mummy Wrapping|3|The Sulfurous Wastes",
  "Shadowy Remnants|2|The Black Curtain",
  "Ancient Kappa Shell|3|The Undercity",
  "Geode|1|Yatendi Canyons",
  "Fibrous Mandragor Root|2|Grothmar Wardowns",
  "Gruesome Ribcage|3|Dragon's Gullet",
  "Kraken Eye|2|Boreas Seabed",
  "Bog Skale Fin|3|Scoundrel's Rise",
  "Sentient Spore|2|Sunward Marches",
  "Ancient Eye|2|Sage Lands",
  "Copper Shilling|3|Cliffs of Dohjok",
  "Frigid Mandragor Husk|3|Norrhart Domains",
  "Bolt of Linen|3|Traveler's Vale",
  "Charr Carving|3|Flame Temple Corridor",
  "Red Iris Flower|3|Regent Valley",
  "Feathered Avicara Scalp|3|Mineral Springs",
  "Margonite Mask|2|Poisoned Outcrops",
  "Quetzal Crest|2|Alcazia Tangle",
  "Plague Idol|3|Wajjun Bazaar",
  "Azure Remains|2|Dreadnought's Drift",
  "Mandragor Root Cake|1|Arkjok Ward",
  "Mahgo Claw|1|Perdition Rock",
  "Mantid Pincer|5|Saoshang Trail",
  "Sentient Seed|3|Fahranur, The First City",
  "Stone Grawl Necklace|2|Sacnoth Valley",
  "Herring|1|Twin Serpent Lakes",
  "Naga Skin|3|Mount Qinkai",
  "Gloom Seed|1|The Falls",
  "Charr Hide|1|The Breach",
  "Ruby Djinn Essence|1|The Alkali Pan",
  "Thorny Carapace|2|Majesty's Rest",
  "Bone Charm (trophy)|3|Rhea's Crater",
  "Modniir Mane|3|Varajar Fells",
  "Superb Charr Carving|3|Dalada Uplands",
  "Roll of Parchment|5|Zen Daijun",
  "Roaring Ether Claw|2|Garden of Seborhin",
  "Branch of Juni Berries|3|Bukdek Byway",
  "Shiverpeak Mane|3|Deldrimor Bowl",
  "Fetid Carapace|3|Eastern Frontier",
  "Moon Shell|2|Gyala Hatchery",
  "Massive Jawbone|1|The Arid Sea",
  "Chromatic Scale|1|Ice Cliff Chasms",
  "Mursaat Token|3|Ice Floe",
  "Sentient Lodestone|1|Bahdok Caverns",
  "Jungle Troll Tusk|3|Tangle Root",
  "Sapphire Djinn Essence|1|Resplendent Makuun",
  "Stone Carving|1|Arborstone",
  "Feathered Caromi Scalp|3|North Kryta Province",
  "Pillaged Goods|1|Holdings of Chokhin",
  "Gold Crimson Skull Coin|1|Haiju Lagoon",
  "Jade Bracelet|3|Tahnnakai Temple",
  "Minotaur Horn|2|Prophet's Path",
  "Frosted Griffon Wing|2|Snake Dance",
  "Silver Bullion Coin|2|Mehtani Keys",
  "Truffle|1|Morostav Trail",
  "Skelk Claw|3|Verdant Cascades",
  "Dessicated Hydra Claw|2|The Scar",
  "Frigid Heart|3|Spearhead Peak",
  "Celestial Essence|3|Nahpui Quarter",
  "Phantom Residue|1|Lornar's Pass",
  "Drake Kabob|1|Issnur Isles",
  "Amber Chunk|3|Ferndale",
  "Glowing Heart|2|Stingray Strand",
  "Saurian Bone|5|Riven Earth",
  "Behemoth Hide|2|Wilderness of Bahdza",
  "Luminous Stone|1|Crystal Overlook",
  "Intricate Grawl Necklace|3|Witman's Folly",
  "Jadeite Shard|3|Shadow's Passage",
  "Gold Doubloon|1|Barbarous Shore",
  "Shriveled Eye|2|Skyward Reach",
  "Icy Lodestone|2|Icedome",
  "Keen Oni Talon|1|Silent Surf",
  "Hardened Hump|2|Nebo Terrace",
  "Pile of Elemental Dust|2|Drakkar Lake",
  "Naga Hide|3|Panjiang Peninsula",
  "Spiritwood Plank|3|Griffon's Mouth",
  "Stormy Eye|1|Pockmark Flats",
  "Skree Wing|3|Forum Highlands",
  "Soul Stone|3|Raisu Palace",
  "Spiked Crest|1|Tears of the Fallen",
  "Dragon Root|1|Drazach Thicket",
  "Berserker Horn|3|Jaga Moraine",
  "Behemoth Jaw|1|Mamnoon Lagoon",
  "Bowl of Skalefin Soup|1|Zehlon Reach",
  "Forest Minotaur Horn|2|Kessex Peak",
  "Putrid Cyst|3|Sunjiang District",
  "Jade Mandible|2|Salt Flats",
  "Maguuma Mane|2|Silverwood",
  "Skull Juju|1|The Eternal Grove",
  "Mandragor Swamproot|3|Lahtenda Bog",
  "Bottle of Vabbian Wine|1|Vehtendi Valley",
  "Weaver Leg|2|Magus Stones",
  "Topaz Crest|1|Diviner's Ascent",
  "Rot Wallow Tusk|2|Pongmei Valley",
  "Frostfire Fang|2|Anvil Rock",
  "Demonic Relic|1|The Ruptured Heart",
  "Abnormal Seed|2|Talmark Wilderness",
  "Diamond Djinn Essence|1|The Hidden City of Ahdashim",
  "Forgotten Seal|2|Vulture Drifts",
  "Copper Crimson Skull Coin|5|Kinya Province",
  "Mossy Mandible|3|Ettin's Back",
  "Enslavement Stone|2|Grenth's Footprint",
  "Elonian Leather Square|5|Jahai Bluffs",
  "Cobalt Talon|2|Vehjin Mines",
  "Maguuma Spider Web|1|Reed Bog",
  "Forgotten Trinket Box|5|Minister Cho's Estate",
  "Icy Hump|3|Iron Horse Mine",
  "Sandblasted Lodestone|1|The Shattered Ravines",
  "Black Pearl|3|Archipelagos",
  "Insect Carapace|3|Marga Coast",
  "Mergoyle Skull|3|Watchtower Coast",
  "Decayed Orr Emblem|3|Cursed Lands",
  "Tempered Glass Vial|5|Mourning Veil Falls",
  "Scorched Lodestone|3|Old Ascalon",
  "Water Djinn Essence|1|Turai's Procession",
  "Guardian Moss|1|Maishang Hills",
  "Dwarven Ale|6|The Floodplain of Mahnkelon",
  "Amphibian Tongue|2|Sparkfly Swamp",
  "Alpine Seed|2|Frozen Forest",
  "Tangled Seed|2|Dry Top",
  "Stolen Supplies|3|Jaya Bluffs",
  "Pahnai Salad|1|Plains of Jarin",
  "Vermin Hide|3|Xaquang Skyway",
];

export const WISHES: readonly Wish[] = LIST.map((line, at) => {
  const [item = "", amount, map = ""] = line.split("|");
  return { at, item, amount: Number(amount), map };
});

/** Our database tells some apart from others with the same name: "Bone Charm (trophy)". */
export const shownItem = (item: string): string => item.replace(/ \(trophy\)$/, "");

/** How many weeks it is since the first one. */
const weekOf = (now: number) => Math.floor((now - FROM) / WEEK);

/** What he wants at a moment, since when and until when. */
export function wishAt(now: number): { wish: Wish; from: number; until: number } {
  const week = weekOf(now);
  const count = WISHES.length;
  return { wish: WISHES[((week % count) + count) % count]!, from: FROM + week * WEEK, until: FROM + (week + 1) * WEEK };
}

/** When he wants something the next time. If it is now, when that began. */
export function startOf({ at }: Wish, now: number): number {
  const week = weekOf(now);
  const count = WISHES.length;
  return FROM + (week + ((((at - week) % count) + count) % count)) * WEEK;
}

/** The Monday in UTC on which a week begins, such as "2027-01-04". */
export const dayOfWeek = (from: number): string => new Date(from).toISOString().slice(0, 10);

/** When the week of a day begins. `null` if that is no day. */
export function weekFrom(day: string | null): number | null {
  const at = day !== null && /^\d{4}-\d{2}-\d{2}$/.test(day) ? Date.parse(`${day}T15:00:00Z`) : NaN;
  return Number.isNaN(at) ? null : wishAt(at).from;
}
