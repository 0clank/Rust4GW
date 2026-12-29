// Whom each of our farms is after, by the name of its route. A `*` stands for the rest of a name. The bots do not say so in a way that
// a program can read, so this is from their descriptions in `bots/farms`. Those that fight at places of their own are not in it, because there
// all foes count. Foes that live on none of the farm's maps do not count, if there are others.

export const HUNTS: Readonly<Record<string, readonly string[]>> = {
  brightclaw: ["Chkkr Brightclaw"],
  corsairs: ["Corsair *"],
  "dragon-moss": ["Dragon Moss"],
  "drake-flesh": ["Irontooth Drake", "Steelfang Drake"],
  feathers: ["Sensali *"],
  "feathers-assassin": ["Sensali *"],
  "feathers-assassin-fast": ["Sensali *"],
  "focus-of-hanaku": ["Focus of Hanaku"],
  "gemstone-margonite": ["Margonite Anur *"],
  "gemstone-stygian": ["Stygian Brute", "Stygian Fiend", "Stygian Golem", "Stygian Horror", "Stygian Hunger"],
  "gemstone-torment": ["* Tormentor"],
  gemstones: ["Margonite Anur *", "Stygian Brute", "Stygian Fiend", "Stygian Golem", "Stygian Horror", "Stygian Hunger", "* Tormentor"],
  "jade-brotherhood": ["Jade Brotherhood *"],
  "missing-daughter": ["Jade Brotherhood *"],
  kappa: ["Kappa"],
  kournans: ["Kournan *"],
  "outcast-halcyon": ["Outcast *"],
  raptors: ["Raptor", "Raptor Nestling"],
  "siege-golems": ["Siege Ice Golem"],
  "skale-fins": ["Frigid Skale", "Ridgeback Skale", "Skale *"],
  skrees: ["Skree *", "Elder Skree *"],
  "spirit-slaves": ["Slave Spirit"],
  "spirit-slaves-assassin": ["Slave Spirit"],
  vaettirs: ["Mist Vaettir", "Scourge Vaettir", "Shadow Vaettir"],
  "varajar-berserkers": ["Berserking *"],
  warden: ["Warden of *"],
  wingstorm: ["Bezzr Wingstorm"],
  zodiac: ["Greater Blood Drinker"],
  "fow-tower-of-courage": ["Abyssal", "Shadow Ranger"],
  "uw-chamber-traps": ["Bladed Aatxe"],
  "am-fah-600-spirit-bond": ["Am Fah *"],
};

/** Those that kill their foes several times before a run is over: after a round they come in again, and all foes are back. */
export const ROUNDS: Readonly<Record<string, number>> = { "am-fah-600-spirit-bond": 4, "spirit-slaves": 4, "spirit-slaves-assassin": 4, vaettirs: 10 };

/** Their foes come in waves, so those who stand on the way without the quest tell nothing: https://wiki.guildwars.com/wiki/Protect_the_Halcyon */
export const IN_WAVES: readonly string[] = ["outcast-halcyon", "gemstones"];

/** Routes that are another way to do a farm that is in the list already: for another class, or for a small team. */
export const SAME_FARM: Readonly<Record<string, string>> = {
  "elite-tomes-ranger": "elite-tomes",
  "feathers-assassin": "feathers",
  "feathers-assassin-fast": "feathers",
  "ministerial-commendations-assassin": "ministerial-commendations",
  "pongmei-assassin": "pongmei",
  "spirit-slaves-assassin": "spirit-slaves",
  "tunnels-of-the-forsaken-small-team": "tunnels-of-the-forsaken",
};
