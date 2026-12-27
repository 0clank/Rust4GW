// What cannot be read from the pages of single builds by rules, decided by reading them.

export interface ByHand {
  /** Written like on the page, and read before all that the page says about the gear. */
  gear?: string;
  /** More attributes, written like on the page. */
  attributes?: string;
  /** For the free places. */
  skills?: string[];
}

const SHIELD = 'tactics shield of Fortitude with "I Can See Clearly Now"';

/** One for each profession. The names of the anniversary weapons stand beside the professions, and the insignias in a list. */
const SELF_KD = {
  warrior: "sentry's insignias \n Vampiric hammer of the Assassin",
  monk: "anchorite's insignias \n Vampiric anniversary hammer of the Necromancer",
  ranger: `sentry's insignias \n Vampiric anniversary sword of the Assassin and ${SHIELD}`,
  necromancer: "sentry's insignias \n Vampiric anniversary scythe of the Assassin",
  mesmer: `prodigy's insignias \n Vampiric axe of the Necromancer and ${SHIELD}`,
  elementalist: `sentry's insignias \n Vampiric anniversary axe of the Necromancer and ${SHIELD}`,
  assassin: "sentry's insignias \n Vampiric daggers of the Ranger",
  ritualist: `sentry's insignias \n Vampiric axe of the Necromancer and ${SHIELD}`,
  dervish: "sentry's insignias \n Vampiric scythe of the Assassin",
  paragon: "centurion's insignias \n Vampiric anniversary daggers of the Necromancer",
};

const MINIONS = {
  gear: "4 tormentor's insignias \n 1 bloodstained insignia \n 40/40 death magic \n Rune of superior vigor \n 2 runes of vitae",
};
const BONDER = { gear: "Radiant insignias \n Runes of attunement \n Hale energy storage staff of enchanting" };

/** By the title behind "Build:", and then in the order of the builds on the page. `null` leaves one out. */
export const BY_HAND: Record<string, (ByHand | null | undefined)[]> = {
  "Any/W Self-KD": Object.values(SELF_KD).map((gear) => ({ gear: gear.replace(/(of the \w+)/, '$1 with "Strength and Honor"') })),
  // "Radiant/Survivor"
  "Mo/A Assassin's Promise Support": [{ gear: "Radiant insignias" }],
  // The page leaves the choice between three attributes with their skills
  "E/A Assassin's Promise": [{ attributes: "Air=12+1+3", skills: ["Lightning Strike", "Chain Lightning", "Air Attunement"] }],
  "Me/A Assassin's Promise": [
    { attributes: "Domination=11+1+3", skills: ["Mistrust", "Chaos Storm"], gear: 'Swift domination staff with "Don\'t Think Twice"' },
  ],
  "R/Rt QZ Ural's Support": [{ attributes: "Channeling=12", skills: ["Signet of Spirits", "Bloodsong", "Painful Bond", "Splinter Weapon"] }],
  "Rt/R QZ Ural's Support": [{ attributes: "Channeling=12+1+3", skills: ["Signet of Spirits", "Bloodsong", "Painful Bond", "Splinter Weapon"] }],
  // The prefix and the kind of bow are in the names
  "R/W Flail Turret": [
    { gear: "Zealous flatbow of the Warrior" },
    { gear: "Vampiric shortbow of the Warrior" },
    { gear: "Zealous flatbow of the Warrior" },
    { gear: "Vampiric shortbow of the Assassin", skills: ["Savage Shot", "Penetrating Attack"] },
  ],
  // "+60HP Staff"
  "Rt/any Soul Twisting Prot": [{ gear: 'Hale staff of Fortitude with "Aptitude not Attitude"' }],
  // "Sentine'sl"
  "W/any Cleave": [{ gear: "Sentinel's insignias" }],
  // The first one is the other two without the elite skill
  "W/D Sand Shards Scythe": [null],
  // The page has staves for the spells and daggers for the attacks
  "Team - 5 Hero BiP Melee Elementalist Support": [{ gear: "Zealous daggers of defense with 15^50" }],
  // Those that take somebody's place come without gear. The first one gets that of the hero before it, and the bonder that of the
  // page about bonders: https://gwpvx.fandom.com/wiki/Build:E/Mo_Ether_Renewal_Bonder
  "Team - 7 Hero Dual Mesmer Discord": [, , , , , , , MINIONS, BONDER],
  "Team - 7 Hero Markway": [, , , , , , , BONDER],
};
