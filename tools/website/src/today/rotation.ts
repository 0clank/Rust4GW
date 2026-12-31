// Which Zaishen quests there are on a day. They come in a fixed order, one after the other, and then from the beginning again:
// https://wiki.guildwars.com/wiki/Zaishen_Mission/cycles, https://wiki.guildwars.com/wiki/Zaishen_Bounty/cycles and
// https://wiki.guildwars.com/wiki/Zaishen_Vanquish/cycles

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
/** New ones come at this time in UTC, in summer as well: https://wiki.guildwars.com/wiki/Daily_activities */
const CHANGE = 16 * HOUR;

export const ZAISHEN = ["mission", "bounty", "vanquish"] as const;
export type Zaishen = (typeof ZAISHEN)[number];

interface Rotation {
  /** A day on which the first one was there. */
  from: string;
  names: readonly string[];
}

export const ROTATIONS: Record<Zaishen, Rotation> = {
  mission: {
    from: "2011-03-03",
    names: [
      "Augury Rock", "Grand Court of Sebelkeh", "Ice Caves of Sorrow", "Raisu Palace", "Gate of Desolation", "Thirsty River", "Blacktide Den",
      "Against the Charr", "Abaddon's Mouth", "Nundu Bay", "Divinity Coast", "Zen Daijun", "Pogahn Passage", "Tahnnakai Temple",
      "The Great Northern Wall", "Dasha Vestibule", "The Wilds", "Unwaking Waters", "Chahbek Village", "Aurora Glade", "A Time for Heroes",
      "Consulate Docks", "Ring of Fire", "Nahpui Quarter", "The Dragon's Lair", "Dzagonur Bastion", "D'Alessio Seaboard",
      "Assault on the Stronghold", "The Eternal Grove", "Sanctum Cay", "Rilohn Refuge", "Warband of Brothers", "Borlis Pass", "Imperial Sanctum",
      "Moddok Crevice", "Nolani Academy", "Destruction's Depths", "Venta Cemetery", "Fort Ranik", "A Gate Too Far", "Minister Cho's Estate",
      "Thunderhead Keep", "Tihark Orchard", "Finding the Bloodstone", "Dunes of Despair", "Vizunah Square", "Jokanur Diggings",
      "Iron Mines of Moladune", "Kodonur Crossroads", "G.O.L.E.M.", "Arborstone", "Gates of Kryta", "Gate of Madness", "The Elusive Golemancer",
      "Riverside Province", "Boreas Seabed", "Ruins of Morah", "Hell's Precipice", "Ruins of Surmia", "Curse of the Nornbear", "Sunjiang District",
      "Elona Reach", "Gate of Pain", "Blood Washes Blood", "Bloodstone Fen", "Jennur's Horde", "Gyala Hatchery", "Abaddon's Gate", "The Frost Gate",
    ],
  },
  bounty: {
    from: "2009-06-11",
    names: [
      "Droajam, Mage of the Sands", "Royen Beastkeeper", "Eldritch Ettin", "Vengeful Aatxe", "Fronis Irontoe", "Urgoz", "Fenrir", "Selvetarm",
      "Mohby Windbeak", "Charged Blackness", "Rotscale", "Zoldark the Unholy", "Korshek the Immolated", "Myish, Lady of the Lake",
      "Frostmaw the Kinslayer", "Kunvie Firewing", "Z'him Monns", "The Greater Darkness", "TPS Regulator Golem", "Plague of Destruction",
      "The Darknesses", "Admiral Kantoh", "Borrguus Blisterbark", "Forgewight", "Baubao Wavewrath", "Joffs the Mitigator", "Rragar Maneater",
      "Chung, the Attuned", "Lord Jadoth", "Nulfastu, Earthbound", "The Iron Forgeman", "Magmus", "Mobrin, Lord of the Marsh",
      "Jarimiya the Unmerciful", "Duncan the Black", "Quansong Spiritspeak", "The Stygian Underlords", "Fozzy Yeoryios",
      "The Black Beast of Arrgh", "Arachni", "The Four Horsemen", "Remnant of Antiquities", "Arbor Earthcall", "Prismatic Ooze", "Lord Khobay",
      "Jedeh the Mighty", "Ssuns, Blessed of Dwayna", "Justiciar Thommis", "Harn and Maxine Coldstone", "Pywatt the Swift", "Fendi Nin",
      "Mungri Magicbox", "Priest of Menzies", "Ilsundur, Lord of Fire", "Kepkhet Marrowfeast", "Commander Wahli", "Kanaxai", "Khabuus",
      "Molotov Rocktail", "The Stygian Lords", "Dragon Lich", "Havok Soulwail", "Ghial the Bone Dancer", "Murakai, Lady of the Night",
      "Rand Stormweaver", "Verata",
    ],
  },
  vanquish: {
    from: "2017-02-15",
    names: [
      "Jaya Bluffs", "Holdings of Chokhin", "Ice Cliff Chasms", "Griffon's Mouth", "Kinya Province", "Issnur Isles", "Jaga Moraine", "Ice Floe",
      "Maishang Hills", "Jahai Bluffs", "Riven Earth", "Icedome", "Minister Cho's Estate", "Mehtani Keys", "Sacnoth Valley", "Iron Horse Mine",
      "Morostav Trail", "Plains of Jarin", "Sparkfly Swamp", "Kessex Peak", "Mourning Veil Falls", "The Alkali Pan", "Varajar Fells",
      "Lornar's Pass", "Pongmei Valley", "The Floodplain of Mahnkelon", "Verdant Cascades", "Majesty's Rest", "Raisu Palace",
      "The Hidden City of Ahdashim", "Rhea's Crater", "Mamnoon Lagoon", "Shadow's Passage", "The Mirror of Lyss", "Saoshang Trail",
      "Nebo Terrace", "Shenzun Tunnels", "The Ruptured Heart", "Salt Flats", "North Kryta Province", "Silent Surf", "The Shattered Ravines",
      "Scoundrel's Rise", "Old Ascalon", "Sunjiang District", "The Sulfurous Wastes", "Magus Stones", "Perdition Rock", "Sunqua Vale",
      "Turai's Procession", "Norrhart Domains", "Pockmark Flats", "Tahnnakai Temple", "Vehjin Mines", "Poisoned Outcrops", "Prophet's Path",
      "The Eternal Grove", "Tasca's Demise", "Resplendent Makuun", "Reed Bog", "Unwaking Waters", "Stingray Strand", "Sunward Marches",
      "Regent Valley", "Wajjun Bazaar", "Yatendi Canyons", "Twin Serpent Lakes", "Sage Lands", "Xaquang Skyway", "Zehlon Reach", "Tangle Root",
      "Silverwood", "Zen Daijun", "The Arid Sea", "Nahpui Quarter", "Skyward Reach", "The Scar", "The Black Curtain", "Panjiang Peninsula",
      "Snake Dance", "Traveler's Vale", "The Breach", "Lahtenda Bog", "Spearhead Peak", "Mount Qinkai", "Marga Coast", "Melandru's Hope",
      "The Falls", "Joko's Domain", "Vulture Drifts", "Wilderness of Bahdza", "Talmark Wilderness", "Vehtendi Valley", "Talus Chute",
      "Mineral Springs", "Anvil Rock", "Arborstone", "Witman's Folly", "Arkjok Ward", "Ascalon Foothills", "Bahdok Caverns", "Cursed Lands",
      "Alcazia Tangle", "Archipelagos", "Eastern Frontier", "Dejarin Estate", "Watchtower Coast", "Arbor Bay", "Barbarous Shore",
      "Deldrimor Bowl", "Boreas Seabed", "Cliffs of Dohjok", "Diessa Lowlands", "Bukdek Byway", "Bjora Marches", "Crystal Overlook",
      "Diviner's Ascent", "Dalada Uplands", "Drazach Thicket", "Fahranur, the First City", "Dragon's Gullet", "Ferndale", "Forum Highlands",
      "Dreadnought's Drift", "Drakkar Lake", "Dry Top", "Tears of the Fallen", "Gyala Hatchery", "Ettin's Back", "Gandara, the Moon Fortress",
      "Grothmar Wardowns", "Flame Temple Corridor", "Haiju Lagoon", "Frozen Forest", "Garden of Seborhin", "Grenth's Footprint",
    ],
  },
};

/** The day whose quests are there now, such as `2026-12-31`. It begins at 16:00 UTC. */
export const questDay = (now: number): string => new Date(now - CHANGE).toISOString().slice(0, 10);
export const beginOf = (day: string): number => Date.parse(day) + CHANGE;
export const endOf = (day: string): number => beginOf(day) + DAY;
export const dayAfter = (day: string, days = 1): string => new Date(Date.parse(day) + days * DAY).toISOString().slice(0, 10);
/** Whether somebody has written a day into the address. The game is not older, and dates end somewhere. */
export const isDay = (text: string): boolean => /^20\d\d-\d\d-\d\d$/.test(text) && !Number.isNaN(Date.parse(text)) && dayAfter(text, 0) === text;

export function questsOf(day: string): Record<Zaishen, string> {
  const nameOf = ({ from, names }: Rotation) => {
    const days = Math.round((Date.parse(day) - Date.parse(from)) / DAY);
    return names[((days % names.length) + names.length) % names.length]!;
  };
  return { mission: nameOf(ROTATIONS.mission), bounty: nameOf(ROTATIONS.bounty), vanquish: nameOf(ROTATIONS.vanquish) };
}
