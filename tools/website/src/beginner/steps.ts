// What a new player does one after the other, from the first area to hard mode. Everything about the game is from https://wiki.guildwars.com:
// "Reforged Mode", "Guild Wars Reforged", "Hero", "M.O.X.", "Skill trainer", "Kakumei", "Signet of Capture", "Hard mode", and the pages of the quests.

import type { ToolKey } from "../site/pages";

/** The campaign in which a character begins. */
export const STARTS = [
  { key: "prophecies", name: "Prophecies", what: "The first campaign. It is slow, explains the most, and gives many skills for free." },
  { key: "factions", name: "Factions", what: "One is level 20 within about 12 hours. It is harder for beginners, and has the best armor early." },
  { key: "nightfall", name: "Nightfall", what: "The one with the heroes: the first of them comes along right from the beginning." },
] as const;
export type Start = (typeof STARTS)[number]["key"];

export interface Link {
  to: ToolKey;
  /** What it leads to, or `null` for the page itself. */
  slug: string | null;
  name: string;
  mode?: "normal" | "hard";
}

export interface Step {
  /** Kept under this name in `steps` of site/owned.ts, so it never changes. */
  slug: string;
  name: string;
  what: string;
  links?: Link[];
  /** Only for characters who began there. */
  only?: readonly Start[];
  /** What one has to own besides the game itself. Whoever does not have it leaves the step out. */
  needs?: string;
}

/** The team that stands below the steps of a stage. */
export type Extra = "team" | "stronger";

export interface Stage {
  name: string;
  /** What it is called for each start, if that differs. */
  names?: Record<Start, string>;
  what: string;
  steps: Step[];
  extra?: Extra;
}

const quest = (slug: string, name: string): Link => ({ to: "quests", slug, name });
const mission = (slug: string, name: string): Link => ({ to: "campaign", slug, name });
/** A film of the way through a mission. Only for those with a full one. */
const tour = (slug: string): Link => ({ to: "tours", slug, name: "Watch the tour" });
const npc = (slug: string, name: string): Link => ({ to: "npcs", slug, name });
const map = (slug: string, name: string): Link => ({ to: "map-viewer", slug, name });

const EYE = "Eye of the North";

export const STAGES: Stage[] = [
  {
    name: "Your first area",
    names: { prophecies: "Ascalon before the Searing", factions: "Shing Jea Island", nightfall: "Istan" },
    what: "Here you get to know the game and choose a second class.",
    steps: [
      {
        slug: "town-crier",
        only: ["prophecies"],
        name: "Talk to the Town Crier in Ascalon City",
        what: "The quest leads you to the trainer of your class and to Devona. It is only there in Reforged Mode, in which new characters begin.",
        links: [quest("getting-started-in-guild-wars", "Getting Started in Guild Wars")],
      },
      {
        slug: "second-class-prophecies",
        only: ["prophecies"],
        name: "Try several second classes before you take one",
        what: "The trainers let you try skills of their class. Your first class stays forever. The second one can only be changed much later, after Ascension, for 500 gold each time.",
        links: [quest("a-second-profession", "A Second Profession")],
      },
      {
        slug: "devona-before-the-searing",
        only: ["prophecies"],
        name: "Get Devona, your first hero",
        what: "She meets you in the Northlands, behind the wall. After Piken Square is safe, she needs help in the Forsaken Tunnels and joins you after that. This is only there in Reforged Mode.",
        links: [quest("a-bastion-in-the-north", "A Bastion In the North"), quest("the-scourge-beneath", "The Scourge Beneath")],
      },
      {
        slug: "leave-ascalon",
        only: ["prophecies"],
        name: "Leave with Sir Tydus when you are done here",
        what: "Nobody can ever come back to this Ascalon. So finish first what you still want to do.",
        links: [quest("ascalon-academy", "Ascalon Academy")],
      },
      {
        slug: "second-class-factions",
        only: ["factions"],
        name: "Do the quests of your class and of a second one",
        what: "The headmasters in Shing Jea Monastery have them. Whose quests you do besides your own becomes your second class, and you can only change it much later. Your first class stays forever.",
        links: [mission("mantid-hatchlings", "The way through Factions")],
      },
      {
        slug: "minister-cho",
        only: ["factions"],
        name: "Win your first mission, Minister Cho's Estate",
        what: "Four people can go. Fill the party with henchmen, who stand in the outpost and cost nothing but a share of the loot.",
        links: [mission("minister-chos-estate", "Minister Cho's Estate"), tour("minister-chos-estate")],
      },
      {
        slug: "zen-daijun",
        only: ["factions"],
        name: "Win Zen Daijun and sail to the mainland",
        what: "It is the last mission of the island. After it the story goes on in Kaineng Center, the capital.",
        links: [mission("zen-daijun", "Zen Daijun"), tour("zen-daijun"), mission("a-masters-burden", "A Master's Burden")],
      },
      {
        slug: "koss",
        only: ["nightfall"],
        name: "Get Koss, your first hero",
        what: "He joins you before the first mission. Heroes get their armor by themselves, level up with you, and use every skill that your account knows.",
        links: [quest("into-chahbek-village", "Into Chahbek Village"), mission("chahbek-village", "Chahbek Village")],
      },
      {
        slug: "second-class-nightfall",
        only: ["nightfall"],
        name: "Choose a second class",
        what: "Take your time with it: it can only be changed much later, for 500 gold each time. Your first class stays forever.",
        links: [quest("secondary-training", "Secondary Training")],
      },
      {
        slug: "sunspear-heroes",
        only: ["nightfall"],
        name: "Get Dunkoro, Melonni and Tahlkora",
        what: "They come with the story, one after the other. Dunkoro heals and Tahlkora protects: with these two nobody has to look for a healer any more.",
        links: [quest("leaving-a-legacy", "Leaving a Legacy"), quest("signs-and-portents", "Signs and Portents"), quest("big-news-small-package", "Big News, Small Package")],
      },
    ],
  },
  {
    name: "On to the first big city",
    names: { prophecies: "On to Lion's Arch", factions: "Kaineng Center", nightfall: "On to the Consulate Docks" },
    what: "From there you can go to the other two campaigns. They have heroes and skills that help you at home, so go before you finish your own story.",
    steps: [
      {
        slug: "warmaster-tydus",
        only: ["prophecies"],
        name: "Take the gifts of Warmaster Tydus in Ascalon City",
        what: "In Reforged Mode he gives you 500 gold, 4 skill points, a bag and kits.",
        links: [quest("surviving-after-the-searing", "Surviving After the Searing")],
      },
      {
        slug: "to-lions-arch",
        only: ["prophecies"],
        name: "Play the missions as far as Lion's Arch",
        what: "Fill your party with henchmen, who stand in every outpost and cost nothing but a share of the loot. In Reforged Mode those of the first areas are stronger, and every mission gives 2,000 experience and 200 gold.",
        links: [mission("the-great-northern-wall", "The Great Northern Wall"), mission("borlis-pass", "Borlis Pass"), mission("the-frost-gate", "The Frost Gate"), mission("gates-of-kryta", "Gates of Kryta")],
      },
      {
        slug: "devona-in-lions-arch",
        only: ["prophecies"],
        name: "Get Devona, if you do not have her yet",
        what: "In Reforged Mode she also joins you in Lion's Arch.",
        links: [quest("the-hero-from-ascalon", "The Hero From Ascalon")],
      },
      {
        slug: "lost-treasure",
        only: ["factions"],
        name: "Get 30 more attribute points",
        what: "Two quests on Shing Jea Island give 15 each. Only characters from Factions get them.",
        links: [quest("lost-treasure", "Lost Treasure"), quest("an-unwelcome-guest", "An Unwelcome Guest")],
      },
      {
        slug: "rising-in-the-ranks",
        only: ["nightfall"],
        name: "Get 30 more attribute points",
        what: "Runduk in the Sunspear Great Hall has two quests with 15 each, as soon as your rank among the Sunspears is high enough.",
        links: [quest("rising-in-the-ranks-master-sergeant", "Master Sergeant"), quest("rising-in-the-ranks-first-spear", "First Spear")],
      },
      {
        slug: "consulate-docks",
        only: ["nightfall"],
        name: "Play the story as far as the Consulate Docks",
        what: "After The Time is Nigh, two quests in Kamadan lead to Lion's Arch and to Kaineng Center.",
        links: [mission("the-time-is-nigh", "The Time is Nigh"), quest("terror-in-tyria", "Terror in Tyria"), quest("plague-in-cantha", "Plague in Cantha")],
      },
    ],
  },
  {
    name: "Your first heroes",
    what: "With seven heroes you can play almost everything without other people. These come quickly, and they are the team below.",
    steps: [
      {
        slug: "sunspears-in-kryta",
        only: ["prophecies"],
        name: "Get four heroes at once",
        what: "Talk to Lionguard Figo in Lion's Arch and close the rifts. In Istan, talk to Kormir: Koss, Dunkoro, Melonni and Tahlkora join you at level 15.",
        links: [quest("sunspears-in-kryta", "Sunspears in Kryta"), quest("battle-preparations", "Battle Preparations")],
      },
      {
        slug: "sunspears-in-cantha",
        only: ["factions"],
        name: "Get four heroes at once",
        what: "Talk to Imperial Guardsman Linro in Kaineng Center and close the rifts. In Istan, talk to Kormir: Koss, Dunkoro, Melonni and Tahlkora join you at level 15.",
        links: [quest("sunspears-in-cantha", "Sunspears in Cantha"), quest("battle-preparations", "Battle Preparations")],
      },
      {
        slug: "sousuke",
        name: "Get Acolyte Sousuke",
        what: "Field General Hayao at the Sun Docks sends you to him in Zehlon Reach. Leave Student Jin alone: you can only do one of the two, and an elementalist helps you more.",
        links: [quest("student-sousuke", "Student Sousuke")],
      },
      {
        slug: "mox",
        name: "Get M.O.X. at level 10",
        what: "The golem waits right outside of Kaineng Center, Lion's Arch and Kamadan, and joins you after a talk. You need a free place in your bags.",
        links: [map("bukdek-byway", "Bukdek Byway"), map("north-kryta-province", "North Kryta Province")],
      },
      {
        slug: "olias",
        name: "Get Olias",
        what: "Dinja at the Consulate Docks has the quest. Olias raises minions, and foes hit those instead of you.",
        links: [quest("all-for-one-and-one-for-justice", "All for One and One for Justice")],
      },
      {
        slug: "vekk-and-gwen",
        needs: EYE,
        name: "Get Ogden, Vekk and Gwen at level 10",
        what: "Len Caldoron in Lion's Arch has the first quest. Kaineng Center and Kamadan have one like it. Vekk can play in the place of Zhed, so your team is complete much earlier.",
        links: [quest("what-lies-beneath", "What Lies Beneath"), quest("the-beginning-of-the-end", "The Beginning of the End")],
      },
    ],
    extra: "team",
  },
  {
    name: "Level 20 and a full team",
    what: "At level 20 nobody gets stronger by fighting any more. From now on skills, armor and heroes make the difference.",
    steps: [
      {
        slug: "team-skills",
        name: "Buy the skills of the team",
        what: "Tohn in Kamadan and Michiko in Kaineng Center teach what your heroes do not bring. What you learn, all your heroes can use. Begin with the two monks. In Reforged Mode a skill costs 500 gold at most, half as much as without it, and one skill point.",
        links: [npc("tohn", "Tohn"), npc("michiko", "Michiko")],
      },
      {
        slug: "best-armor",
        name: "Buy the best armor in Kaineng Center",
        what: "Kakumei makes it for 1,000 gold and some materials for each piece. Prestige armor costs more, but only looks different. Your heroes need none.",
        links: [npc("kakumei", "Kakumei")],
      },
      {
        slug: "attribute-points-prophecies",
        only: ["prophecies"],
        name: "Get 30 more attribute points",
        what: "Two quests give 15 each, one in the Crystal Desert and one in Droknar's Forge. Only characters from Prophecies get them.",
        links: [quest("forgotten-wisdom", "Forgotten Wisdom"), quest("the-heros-challenge", "The Hero's Challenge")],
      },
      {
        slug: "zhed",
        name: "Get Zhed Shadowhoof",
        what: "He comes with the story of Nightfall in Kourna, and takes the place of Koss. That helps most if you fight in melee yourself.",
        links: [mission("centaur-blackmail", "Centaur Blackmail")],
      },
      {
        slug: "hero-tutorial",
        needs: EYE,
        name: "Learn to place your heroes with flags",
        what: "Burol Ironfist in Boreal Station shows how. It is worth it for fights in which your heroes should not stand close together.",
        links: [quest("hero-tutorial", "Hero Tutorial")],
      },
    ],
  },
  {
    name: "Cheap runes and your first two elites",
    what: "Elite skills are the strongest ones. Nobody sells them: you kill a boss that has one and take it with a Signet of Capture. These two are enough for the next team.",
    steps: [
      {
        slug: "cheap-runes",
        name: "Put cheap runes into all armor",
        what: "Rune traders in the big cities have them. The shopping list of the team below has all of them with their prices. Leave the expensive Rune of Superior Vigor for later.",
      },
      {
        slug: "signet-of-capture-prophecies",
        only: ["prophecies"],
        name: "Get your first Signet of Capture",
        what: "Magi Malaquire in Lion's Arch gives you one. Skill trainers sell more of them.",
        links: [quest("malaquires-test", "Malaquire's Test")],
      },
      {
        slug: "signet-of-capture-factions",
        only: ["factions"],
        name: "Get your first Signet of Capture",
        what: "Minister Jaisan in Kaineng Center gives you one. Skill trainers sell more of them.",
        links: [quest("ministers-test", "Minister's Test")],
      },
      {
        slug: "signet-of-capture-nightfall",
        only: ["nightfall"],
        name: "Get your first Signet of Capture",
        what: "Elder Jonah in Marga Coast gives you one. Skill trainers sell more of them.",
        links: [quest("capturing-the-signet-of-capture", "Capturing the Signet of Capture")],
      },
      {
        slug: "word-of-healing",
        name: "Capture Word of Healing for Dunkoro",
        what: "Ziinfaun Lifeforce in Xaquang Skyway has it, not far from Kaineng Center. You can only take it if monk is your first or second class. After that every hero can use it.",
        links: [{ to: "foes", slug: "ziinfaun-lifeforce", name: "Ziinfaun Lifeforce" }, map("xaquang-skyway", "Xaquang Skyway")],
      },
      {
        slug: "norgu",
        name: "Get Norgu",
        what: "He comes with the story of Nightfall in Vabbi. If you chose Goren there, he joins you later in Vehtendi Valley.",
        links: [quest("the-role-of-a-lifetime", "The Role of a Lifetime"), quest("gain-norgu", "Gain Norgu")],
      },
      {
        slug: "energy-surge",
        name: "Capture Energy Surge for Norgu",
        what: "Milefaun Mindflayer in Mourning Veil Falls has it. You can only take it if mesmer is your first or second class.",
        links: [{ to: "foes", slug: "milefaun-mindflayer", name: "Milefaun Mindflayer" }, map("mourning-veil-falls", "Mourning Veil Falls")],
      },
    ],
    extra: "stronger",
  },
  {
    name: "Finish your story",
    what: "The last missions are the hardest ones of a campaign, so get the stronger team first. Whoever wins the last one opens the hard mode of this campaign for all characters with level 20.",
    steps: [
      {
        slug: "finish-prophecies",
        only: ["prophecies"],
        name: "Win Hell's Precipice",
        what: "It is the last mission of Prophecies. The campaign page has every step until then.",
        links: [mission("hells-precipice", "Hell's Precipice")],
      },
      {
        slug: "finish-factions",
        only: ["factions"],
        name: "Win Imperial Sanctum",
        what: "It is the last mission of Factions. In the simulation the teams of this page rarely win it, but most stronger ones do. The campaign page has every step until then, and where our bots play it, also the way.",
        links: [mission("imperial-sanctum", "Imperial Sanctum"), tour("imperial-sanctum"), { to: "leaderboard", slug: "imperial-sanctum", mode: "normal", name: "Teams that win it" }],
      },
      {
        slug: "finish-nightfall",
        only: ["nightfall"],
        name: "Win Abaddon's Gate",
        what: "It is the last mission of Nightfall. The campaign page has every step until then.",
        links: [mission("abaddons-gate", "Abaddon's Gate")],
      },
    ],
  },
  {
    name: "Hard mode",
    what: "Foes are stronger there and leave more behind, and the big titles begin. Whoever is here is no beginner any more.",
    steps: [
      {
        slug: "team-for-hard-mode",
        name: "Choose a team for hard mode",
        what: "The teams of this page lose most of their runs there. The team finder has stronger ones for each map, and can leave out those with heroes or elites that you do not have.",
        links: [{ to: "team-finder", slug: null, name: "Team finder" }, { to: "collections", slug: "vanquish-cantha", name: "A team for each map of Cantha" }],
      },
      {
        slug: "first-vanquish",
        name: "Vanquish your first map",
        what: "That means to kill every foe on it in hard mode. The guide shows what is dangerous for your team, and My progress which map is easiest for it.",
        links: [{ to: "vanquish-guide", slug: null, name: "Vanquish guide" }, { to: "progress", slug: null, name: "My progress" }],
      },
      {
        slug: "quest-of-the-day",
        name: "Do a Zaishen quest of the day",
        what: "Each day there is a new mission, a new bounty and a new vanquish with a reward on top.",
        links: [{ to: "today", slug: null, name: "Today" }],
      },
    ],
  },
];
