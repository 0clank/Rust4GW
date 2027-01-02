// What the pages say about our routes, for somebody who plays them by hand. Most descriptions in the folder `bots` do for that too. Here are others for
// those that tell how the bot is used. They have the same facts, and nothing more.

const getIn = (where: string, begins: string) =>
  `Getting in costs 1 platinum or a Passage Scroll to the ${where}. In the Pantheon bonus week, one week out of nine, it is free. ${begins}`;
const TO_FISSURE = getIn("Fissure of Woe", "It begins in the Chantry of Secrets. If you cannot travel there, go in from the Temple of the Ages.");
const TO_UNDERWORLD = getIn("Underworld", "It begins in the Temple of the Ages. If you cannot travel there, go in from the Chantry of Secrets.");
const STRONG = "Needs a full hero team that clears hard mode easily.";
const AGAIN = "Do not complete the quest: abandon it and take it again for each run.";

/** By the file in the folder `bots`, as in `BotRoute`. */
export const NOTES: Readonly<Record<string, string>> = {
  "farms/brightclaw":
    "Kills Chkkr Brightclaw in Melandru's Hope for his green item, with spirits, as an assassin with ritualist skills. Draw him to a safe place with a bow. The hero only makes you faster on the way. Not proven yet.",
  "farms/elite_tomes": `Goes from an outpost to a boss of one profession, and kills him in hard mode for the elite tome that he can drop. It begins in Zos Shivros Channel for Warrior and Ranger, Lutgardis Conservatory for Monk, Rilohn Refuge for Necromancer, Tarnished Haven for Mesmer, Chantry of Secrets for Elementalist, Bai Paasu Reach for Assassin, the Kurzick side of Unwaking Waters for Ritualist, Honur Hill for Paragon, and Venta Cemetery for Dervish.

Take a full team of heroes that clears hard mode. If the boss is not where he is expected, search the rest of the map. For Ritualist and Paragon no place is known, so these take longer. Not proven yet.`,
  "farms/feathers_sin":
    "Kills the sensali in Jaya Bluffs with a scythe and Onslaught, alone, for feathers and bones, and opens the chests on the way. Between two groups, wait for 455 health and 37 energy, but not longer than 30 seconds. A Birthday Cupcake helps. Not proven yet.",
  "farms/feathers_sin_fast":
    "Kills the sensali in Jaya Bluffs with a scythe and Onslaught, alone, for feathers and bones, and opens the chests on the way. Unlike in Feathers, Assassin, you do not wait for health and energy between two groups, which is faster and more dangerous. A Birthday Cupcake helps. Not proven yet.",
  "farms/focus_hanaku":
    "Kills Hanaku in Rhea's Crater with a scythe, under Shadow Form, for his focus, which is a green item. The seven heroes draw his guards away at the beginning. If a ranger stands in his group, begin again.",
  "farms/gemstones":
    "Defends Zhellix against the 19 waves in The Ebony Citadel of Mallyx, for all four kinds of gemstones. Needs access to Mallyx, so all four parts of the Domain of Anguish done in his quest. Do not kill Mallyx: that ends the quest, and you would have to do all four parts again. The build is for an elementalist, others play their own. Razah has to be a mesmer. For best results have the full Lightbringer title. For your own team: two ritualists with Soul Twisting and Signet of Spirits, two necromancers with Blood is Power and a minion master, and three mesmers with Energy Surge.",
  "farms/jade_brotherhood": `Kills the Jade Brotherhood of the quest The Missing Daughter in Bukdek Byway, for jade bracelets and items with requirement 8. ${AGAIN} Needs General Morgahn or another paragon hero, with 16 in Command, 10 in Restoration Magic and the rest in Leadership.`,
  "farms/kournans": `Kills the Kournans of the quest Fish in a Barrel in Sunward Marches at once, for items with requirement 8 and runes. ${AGAIN} Needs Margrid the Sly, Xandra and General Morgahn, or other heroes of the same professions.`,
  "farms/minotaurs":
    "Kills the minotaurs of Prophet's Path for their horns, which can be salvaged for materials or given to Nicholas the Traveler. Take a party of 6 with a solid hero team, and a build of your own that works without combos.",
  "farms/missing_daughter": `Kills the Jade Brotherhood of the quest The Missing Daughter in Bukdek Byway at once, as an elementalist with three heroes. ${AGAIN} Needs Pyre Fierceshot, Xandra and General Morgahn, or other heroes of the same professions.`,
  "farms/outcast_halcyon":
    "Defends the ship in Boreas Seabed against waves of outcasts for the quest Protect the Halcyon, alone as a ranger with necromancer as second profession. The quest must be available to the character. Never take its reward: abandon the quest, and take it again from Captain Lexis for each run. Zos Shivros Channel has to be on the map. Not proven yet.",
  "farms/wingstorm":
    "Kills Wingstorm in Drazach Thicket for his green item, with spirits, as an assassin with ritualist skills. Seven heroes kill the two groups in front of him first, and then wait near the entrance. Not proven yet.",
  "farms/zodiac": `Kills four groups of Greater Blood Drinkers in Urgoz' Warren under Shadow Form, for zodiac weapons. Needs General Morgahn or another paragon hero. Needs birthday cupcakes: without one the dredges do not lose sight of you.

Nobody can travel to Urgoz' Warren. Getting in takes a Passage Scroll to Urgoz' Warren. In the bonus week of the Factions elite missions, one week out of nine, it is free in Kaineng Center. Stay in the outpost of the Warren after a run: all further runs begin there without a scroll.

Works in normal and hard mode.`,
  "missions/fow": `Clears the whole Fissure of Woe with all of its quests but the reward of The Hunt, and opens the chests. Take a party of eight with very good heroes, some of them with a skill to revive that can be used more than once, and a build with range, so that you do not pull more groups than you want. If the whole party dies, the run is over. Takes about 75 minutes.

${TO_FISSURE}

Consets in hard mode, summoning stones, two honeycombs at the start, candy apples and pumpkin pie help.`,
  "missions/fow_tower_of_courage": `Kills the abyssals and the rangers at the Tower of Courage in the Fissure of Woe with Whirling Defense, for obsidian shards. For best results have at least rank 5 in the titles of the Deldrimor, the Asura and the Norn. Needs Ogden and General Morgahn, or another monk and another paragon hero. They only help at the beginning.

${TO_FISSURE}`,
  "missions/froggy":
    "Clears both floors of Bogroot Growths with the quest Giriff's War, for the frog scepter from the chest at the end. Needs good heroes, and a build with range, so that you do not pull more groups than you want in the crowded rooms. A good team is Razah, Gwen, Olias, Master of Whispers, Xandra, Ogden and Acolyte Sousuke. Takes about 32 minutes in normal mode, and 41 in hard mode with consets.",
  "missions/glint_challenge":
    "Defends the baby dragon in Glint's Challenge with a full team in normal mode, for the Cloth of the Brotherhood from the chest at the end. The builds of the heroes are outdated, because the game made some of these skills weaker on 2024-06-26. Your own team of 8 will do as well. Best take staves, wands and focus items away from yourself and the heroes, so that the foes do not cast Chaos Storm on them. The team is from the article \"7 Hero AFK Glint's Challenge Farm\" of the PvX wiki.",
  "missions/kilroy":
    "Does Kilroy Stonekin's Punch-Out Extravaganza with the fists, again and again, and takes the quest and its reward in Gunnar's Hold. Only for assassins, in normal mode. As much as possible in Dagger Mastery and Critical Strikes. Best with a superior rune of Vigor, runes of Clarity and Recovery, and Stalwart insignias or better. Nobody has proven that one survives it, so do not go with a character that must not die.",
  "missions/ministerial_commendations":
    "Plays A Chance Encounter in hard mode for Ministerial Commendations. The character has to be able to enter that mission from Kaineng Center. For best results have 13 in Earth Prayers, 7 in Mysticism, 4 in Wind Prayers, 10 in Tactics and 10 in Swordsmanship, and Blessed or Windwalker insignias. Heroes 1, 2 and 3 are mesmers with Energy Surge, and hero 2 has Mystic Healing. Hero 4, a mesmer: Stand Your Ground! and Make Haste! Hero 5, a ritualist: Signet of Spirits, Splinter Weapon, Essence Strike, Mend Body and Soul, Spirit Light, Mystic Healing. Hero 6, a ritualist: Soul Twisting, Shelter, Union, Displacement, Armor of Unfeeling, Boon of Creation, Mystic Healing. Hero 7, a necromancer: Blood Bond, Spirit Transfer, Recovery.",
  "missions/ministerial_commendations_sin":
    "Plays A Chance Encounter in hard mode for Ministerial Commendations, with an assassin who fights with a sword. The character has to be able to enter that mission from Kaineng Center. Hero 4 has Ward Against Melee, and hero 7 has Soul Twisting, Shelter, Union, Displacement and Armor of Unfeeling. Not proven yet.",
  "missions/nexus_challenge": "Plays the challenge mission The Shadow Nexus in normal mode for the mysterious armor pieces: two rounds around its nine groups, with a party of 4.",
  "missions/soo":
    "Clears the three floors of Shards of Orr with the quest Lost Souls, for the Dragon Bone Staff from the chest at the end. Do not save on heroes, and take a build with range, so that you do not pull more groups than you want in the crowded rooms. A good team is Razah, Gwen, Olias, Xandra, Ogden, Dunkoro and Kahmu. Takes about 45 minutes in normal mode, and 60 in hard mode with consets. Powerstones of Courage help against a deep death penalty.",
  "missions/sunspear_armor": "Plays the challenge mission Dajkah Inlet for the sunspear armor pieces: kills its five lords. Needs a full hero team.",
  "missions/underworld": `Clears the whole Underworld with up to ten of its quests, and opens the chests of the Reapers. Ectoplasm drops on the way. The quest The Four Horsemen needs an assassin or a ritualist with spirits, and all others leave it out. Take a party of eight with very good heroes, some of them with a skill to revive that can be used more than once, and the healers in slots 6 to 8. Take a build with range, so that you do not pull more groups than you want. If the whole party dies, the run is over. Only tested in normal mode. Takes about 2 and a half hours.

${TO_UNDERWORLD}

Consets in hard mode and summoning stones help. The quest The Nightman Cometh is not in this route. The chests of the quests can hold a Crystalline Sword, which is purple.`,
  "missions/underworld_pantheon": `Kills two Aatxes beside the entrance of the Underworld, for ectoplasm. Works alone and with any profession, with the spirits of a ritualist. Take a staff and at least 35 energy, and no melee weapon. Best in normal mode. In hard mode it depends on where the Aatxes are and whom they attack.

${TO_UNDERWORLD}`,
  "missions/underworld_plains_trainer": `Practises for the Chaos Plains of the Underworld: a scythe under Shadow Form. Not proven yet.

Practise on the targets of the Isle of the Nameless first, which costs nothing. In the Underworld itself, take your own party, clear the first chamber, run through the mountains and fight at the first spot of the plains.

${TO_UNDERWORLD}`,
  "missions/uw_chamber_traps": `Kills two groups of Aatxes in the first room of the Underworld with traps, alone, for ectoplasm. Needs 16 in Wilderness Survival, 15 in Expertise and 55 energy. Not proven yet.

${TO_UNDERWORLD}`,
  "missions/vsf_perma_tank":
    "Runs as an assassin under Shadow Form from Umbral Grotto to Justiciar Thommis in Slavers' Exile, draws the foes there to a wall and holds them, while the heroes kill them from behind it. It ends when no foe is left near the wall, and does not go on to the chest. You must have completed the story of Eye of the North once.",
  "runs/nf_q8_chests": "Runs along Barbarous Shore as an assassin, alone, and opens the chests on the way, for items with requirement 8. Needs lockpicks.",
  "runs/rheas_crater":
    "Runs through Rhea's Crater as an assassin and opens a chest near the shrine in its middle, and one on the way to the left. Needs lockpicks. Let the first foes kill you on purpose, to come back to life at the shrine.",
  "runs/tasca":
    "Runs through Tasca's Demise and opens the chests on the way. Needs lockpicks, and a Birthday Cupcake helps. For best results have 12 in Shadow Arts, 3 in Deadly Arts, 16 in Mysticism as a dervish, a staff with 20 energy and 20% longer enchantments, caster weapons on all heroes, Windwalker insignias on all armor, and a rune of superior Vigor. The heroes stay at the entrance and heal from there.",
  "titles/deldrimor":
    "Clears the Secret Lair of the Snowmen again and again for the Deldrimor title. You must have the four map pieces, and have finished the dungeon once before. Needs good heroes, best with two healers, and a build with range, so that you do not pull more groups than you want. Pick up the keys. Takes 10 to 15 minutes in normal mode.",
  "titles/ldoa":
    "Levels a character before the Searing up to 20, for the title Legendary Defender of Ascalon. Level 1: get the bonus weapons of the account, do the first quests and kill worms outside Ashford Abbey. Levels 2 to 9: the quest Charr at the Gate again and again. Levels 10 to 19: the quest Farmer Hamnet, which is only offered on some days. The Igneous Summoning Stone does much of the fighting. Travel to safety when you are below a third of your health. You can still die, so this is not safe for the Survivor title.",
  "titles/lightbringer": `Clears a part of The Mirror of Lyss for the Lightbringer title, taking the blessing first. ${STRONG}`,
  "vanquishes/drazach_thicket": `Vanquishes Drazach Thicket for Kurzick points, as a shorter alternative to Ferndale. ${STRONG} A few foes are easily missed on this way.`,
  "vanquishes/ferndale": `Vanquishes Ferndale for Kurzick points. ${STRONG} A few foes are easily missed on this way.`,
  "vanquishes/mount_qinkai": `Vanquishes Mount Qinkai for Luxon points. ${STRONG}`,
  "vanquishes/silent_surf": `Vanquishes Silent Surf for Luxon points. ${STRONG}`,
};

/** What the pages say about the route of this file, or what its own description says. */
export const noteOf = (file: string, about: string): string =>
  // Those of the campaign have a number in their names, which changes
  NOTES[file] ?? about.replace(/The bot leaves the bonus out/, "The way here leaves the bonus out").replace(/, which no bot plays/, ", whose way is not here yet");
