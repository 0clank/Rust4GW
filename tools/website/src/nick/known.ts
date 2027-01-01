// Farms that players have written down in the wikis for what Nicholas wants. The facts are theirs, and the words are ours.

export interface KnownFarm {
  /** The name of the map in the wiki. */
  map: string;
  /** The outpost to begin in. Otherwise it is the nearest one. */
  from?: string;
  what: string;
  /** The page says that one can do it alone. */
  isSolo?: true;
  /** Its page in the PvX wiki. Otherwise it is from the page of the item in the official wiki, under "Farming". */
  pvx?: string;
}

const JULY = "Guide:Nicholas the Traveler Farming/July 2009";
const DECEMBER = "Guide:Nicholas the Traveler Farming/December 2010";

/** By what the foes drop, the best one first. https://wiki.guildwars.com/wiki/ and then the name of the item, read on 2027-01-01 */
export const KNOWN: Record<string, readonly KnownFarm[]> = {
  "Roaring Ether Heart": [{ map: "The Mirror of Lyss", from: "Dzagonur Bastion", what: "Nine groups of four elementals in the east, most of them with three Roaring Ethers. Kill the djinn first, and then the Ethers that can still resurrect." }],
  "Roaring Ether Claw": [{ map: "The Mirror of Lyss", from: "Dzagonur Bastion", what: "Nine groups of four elementals in the east, most of them with three Roaring Ethers. Kill the djinn first, and then the Ethers that can still resurrect." }],
  "Leathery Claw": [{ map: "Dragon's Gullet", from: "Grendich Courthouse", what: "East and then north-east through Flame Temple Corridor, to the Hydras. There are also small groups of Charr." }],
  "Azure Crest": [{ map: "Rhea's Crater", from: "The Aurios Mines", what: "Two groups of Rockhide Dragons, right outside the outpost." }],
  "Jotun Pelt": [{ map: "Drakkar Lake", from: "Sifhalla", isSolo: true, what: "The Jotun in the north-west corner, for 2 to 7 pelts. The portal of the dungeon brings them back. Spirits work well." }],
  "Heket Tongue": [
    { map: "Gandara, the Moon Fortress", from: "Pogahn Passage", isSolo: true, what: "Groups of Heket close to the outpost that only fight hand to hand, so that it is quick." },
    { map: "Barbarous Shore", from: "Camp Hojanu", what: "Six groups of Heket outside the outpost. The Blue Tongues heal the others, so stop them." },
  ],
  "Mountain Troll Tusk": [{ map: "Talus Chute", from: "Droknar's Forge", what: "West from the outpost, all Mountain Trolls on the way to the bosses Krogg Shmush and Whuup Buumbuul. Then begin again." }],
  "Kournan Pendant": [{ map: "Dejarin Estate", from: "Kodonur Crossroads", what: "South to the groups of Kournans, most of them at the fortress at the south end of the grass." }],
  "Singed Gargoyle Skull": [{ map: "Diessa Lowlands", from: "Nolani Academy", isSolo: true, what: "Around the south-west with its Gargoyles, for about 20 skulls. Bring something against the health that Conjure Phantasm of the Shatter Gargoyles takes." }],
  "Dredge Incisor": [
    { map: "Melandru's Hope", from: "Brauer Academy", what: "East to several groups of Dredge, some with Fungal Wallows. Spirits are enough." },
    { map: "Ferndale", from: "Aspenwood Gate (Kurzick)", what: "South-west, where many Dredge are close to the outpost." },
  ],
  "Stone Summit Badge": [{ map: "Traveler's Vale", from: "Yak's Bend", what: "Stone Summit of low levels, for 12 to 18 badges. Nearly any farming build works, but they remove enchantments." }],
  "Krait Skin": [{ map: "Arbor Bay", from: "Vlox's Falls", what: "Many Krait, right outside the outpost." }],
  "Inscribed Shard": [
    { map: "Nightfallen Jahai", from: "Gate of Torment", what: "North to the shrine, and then north-west to the monoliths." },
    { map: "The Ruptured Heart", from: "The Mouth of Torment", what: "North-west of the outpost." },
  ],
  "Feathered Scalp": [{ map: "Sunqua Vale", from: "Tsumei Village", what: "North to Wulk Cragfist: about 11 Sensali in 3 minutes, for 2 or 3 scalps." }],
  "Mummy Wrapping": [{ map: "Joko's Domain", from: "Bone Palace", what: "8 to 10 groups on the sand and the granite in about 20 minutes, some of them with Desert Wurms." }],
  "Shadowy Remnants": [
    { map: "The Black Curtain", from: "Temple of the Ages", what: "Fog Nightmares that appear out of the ground: south, then south-east and north again." },
    { map: "Talmark Wilderness", from: "Temple of the Ages", what: "Across the green parts, with Fog Nightmares between Oakhearts and Minotaurs." },
  ],
  Geode: [{ map: "The Mirror of Lyss", from: "Mihanu Township", what: "South-east to groups of five beetles, for 4 or 5 geodes. Keep away from the patrols." }],
  "Fibrous Mandragor Root": [{ map: "Grothmar Wardowns", from: "Longeye's Ledge", what: "The groups of Mandragors in the west, from the outpost to the south." }],
  "Gruesome Ribcage": [{ map: "Dragon's Gullet", from: "Grendich Courthouse", what: "Through Flame Temple Corridor to groups of 2 to 4 Abominations, for 6 or 7 ribcages. Pull the groups of tar with a bow." }],
  "Kraken Eye": [{ map: "Boreas Seabed", from: "Zos Shivros Channel", what: "Right from the exit: 3 to 5 Kraken Spawn in the hollow, and about six more around the islands in the north." }],
  "Bog Skale Fin": [{ map: "North Kryta Province", from: "Lion's Arch", isSolo: true, pvx: JULY, what: "The swamp outside the outpost is full of Skales. Somebody alone with damage to all around needs less than 5 minutes for 2 to 8 fins, such as a dervish with Avatar of Dwayna." }],
  "Sentient Spore": [{ map: "Holdings of Chokhin", from: "Mihanu Township", what: "Take the Plant Hunt bounty and follow the canyon north, around the open place with many plants, and then west for another round." }],
  "Ancient Eye": [{ map: "Sage Lands", from: "The Wilds", what: "Wind Riders close to the exit to Mamnoon Lagoon, and more of them inside it." }],
  "Copper Shilling": [
    { map: "Cliffs of Dohjok", from: "Beknur Harbor", what: "Patrols of corsairs, for about 4 shillings." },
    { map: "Chahbek Village", isSolo: true, what: "The mission, in 3 minutes for 1 to 5 shillings." },
  ],
  "Frigid Mandragor Husk": [{ map: "Ice Cliff Chasms", from: "Eye of the North", isSolo: true, what: "Five groups of Mandragors, past everybody else. It works with Signet of Spirits, Disenchantment, Shadowsong and Mend Body and Soul." }],
  "Charr Carving": [{ map: "Fort Ranik", isSolo: true, what: "The mission alone. One run should give enough for all five gifts." }],
  "Charr Hide": [
    { map: "Fort Ranik", isSolo: true, what: "The mission in normal mode, to Siegemaster Lormar and the trebuchets, for five hides or more. Blocking helps most. The lever at the beginning lets more Charr in." },
    { map: "Nolani Academy", isSolo: true, pvx: JULY, what: "The mission in normal mode, with damage to all around against Charr of level 8." },
  ],
  "Feathered Avicara Scalp": [
    { map: "Talus Chute", from: "Droknar's Forge", isSolo: true, pvx: JULY, what: "Many Avicara, such as with the 55 monk, or 600 and Smite." },
    { map: "Tasca's Demise", from: "The Granite Citadel", isSolo: true, pvx: JULY, what: "6 to 10 Avicara in 1 or 2 minutes around the exit to Mineral Springs. Go through it to bring them back." },
  ],
  "Margonite Mask": [{ map: "Nundu Bay", what: "The mission. Do not learn the skill of Elder Jonah: then the gates open, but nobody attacks, and the foes around are free to kill." }],
  "Quetzal Crest": [{ map: "Verdant Cascades", from: "Umbral Grotto", what: "The south-west, with about 90 Quetzals." }],
  "Plague Idol": [{ map: "Wajjun Bazaar", from: "The Marketplace", what: "The Am Fah along the way in the east. The quest Deactivating P.O.X. brings more of them, and Jade Brotherhood who help." }],
  "Azure Remains": [
    { map: "Witman's Folly", from: "Port Sledge", what: "About 20 Azure Shadows in the south-east corner, and two bosses." },
    { map: "Talus Chute", from: "Camp Rankor", what: "Two groups of Azure Shadows." },
  ],
  "Mandragor Root": [{ map: "Arkjok Ward", from: "Yohlon Haven", what: "About 25 groups of 3 to 5 Mandragors, for 3 or 4 roots. Beetle Queens heal others close to them." }],
  "Mahgo Claw": [{ map: "Perdition Rock", from: "Ember Light Camp", isSolo: true, what: "Two groups of Mahgo Hydras, sometimes three, for any build that lives through Fire Magic. The Phantoms close to them blind." }],
  "Mantid Pincer": [
    { map: "Kinya Province", from: "Ran Musu Gardens", isSolo: true, what: "25 to 30 mantids of level 1 and 2, right outside the outpost." },
    { map: "Saoshang Trail", from: "Seitung Harbor", what: "Up to 37 mantids up to level 11." },
  ],
  "Sentient Seed": [{ map: "Fahranur, The First City", from: "Blacktide Den", what: "Most of the plants are along the south edge." }],
  "Stone Grawl Necklace": [{ map: "Sacnoth Valley", from: "Doomlore Shrine", what: "The grawl are in the valleys in the south-west, with two bosses. Rebel Yell helps against the Charr on the way." }],
  "Naga Skin": [{ map: "Archipelagos", from: "Jade Flats (Luxon)", what: "The two islands in the south, with about 50 Naga, two bosses and a few Kappa." }],
  "Ruby Djinn Essence": [{ map: "The Alkali Pan", from: "Bone Palace", what: "West and then north-west: four pairs of djinn." }],
  "Sapphire Djinn Essence": [{ map: "The Alkali Pan", from: "Bone Palace", what: "West and then north-west over a bridge: four pairs of djinn." }],
  "Diamond Djinn Essence": [{ map: "The Hidden City of Ahdashim", what: "The quest Gift of the Djinn brings more djinn." }],
  "Water Djinn Essence": [
    { map: "Turai's Procession", from: "Gate of Desolation", what: "Many djinn among many other foes, for a team with heroes." },
    { map: "Mehtani Keys", from: "Kodlonu Hamlet", what: "Talk to Captain Bolduhr: 11 djinn of level 15 come in waves." },
  ],
  "Thorny Carapace": [
    { map: "Sage Lands", from: "Druid's Overlook", what: "The devourers in the dry middle, around the outpost." },
    { map: "Ettin's Back", from: "Ventari's Refuge", what: "The devourers east of the outpost, between Thorn Stalkers and centaurs." },
  ],
  "Branch of Juni Berries": [{ map: "Marga Coast", what: "No foe drops them. Chuno gives one for every 5 foes that Toma eats within 3 minutes in the quest Insatiable Appetite, again and again. He only eats foes with little health left, so bring healers and hurt them yourself." }],
  "Shiverpeak Mane": [{ map: "Deldrimor Bowl", from: "Beacon's Perch", what: "The Shiverpeak centaurs of the whole map. Spirits work well, but neither conditions nor damage of the elements." }],
  "Fetid Carapace": [
    { map: "Eastern Frontier", from: "Frontier Gate", what: "Devourers under the ground, along the south half of the wall." },
    { map: "Ruins of Surmia", what: "The beginning of the mission is full of devourers." },
  ],
  "Moon Shell": [{ map: "Gyala Hatchery", from: "Leviathan Pits", what: "Many Leviathans in the south and west, with two bosses close to each other, for 2 or 3 shells." }],
  "Massive Jawbone": [
    { map: "Vulture Drifts", from: "Dunes of Despair", what: "About a dozen Sand Giants, and wurms." },
    { map: "The Scar", from: "Destiny's Gorge", what: "Sand Giants, Sand Wurms and Dune Burrowers." },
  ],
  "Chromatic Scale": [{ map: "Battledepths", from: "Central Transfer Chamber", what: "Three groups of Chromatic Drakes on the short way. A monk with 55 health or an assassin can hold and kill them with Shadow Form." }],
  "Mursaat Token": [
    { map: "Ice Floe", from: "Thunderhead Keep", what: "The patrols of Mursaat and Jade in the open part, and on to Marhan's Grotto." },
    { map: "Abaddon's Mouth", what: "The whole mission, in 10 to 15 minutes with good heroes." },
  ],
  "Sentient Lodestone": [
    { map: "Barbarous Shore", from: "Camp Hojanu", what: "9 groups along the wall in the west, in about 10 minutes." },
    { map: "Dejarin Estate", from: "Pogahn Passage", what: "3 groups of elementals, and one or two more at the east edge." },
  ],
  "Jungle Troll Tusk": [
    { map: "Tangle Root", from: "Henge of Denravi", what: "Trolls of level 14 and 18, for about three tusks." },
    { map: "Reed Bog", from: "Ventari's Refuge", what: "Small and large groups of trolls behind Ettin's Back, for about six tusks in a short run." },
  ],
  "Stone Carving": [
    { map: "Morostav Trail", from: "Durheim Archives", what: "West: 12 elementals of stone, and a boss with his group." },
    { map: "Arborstone", what: "The stone guardians. Three of the four bosses are close to each other, without others around." },
  ],
  "Feathered Caromi Scalp": [
    { map: "Stingray Strand", from: "Sanctum Cay", what: "Many Caromi: about 10 scalps for the whole map." },
    { map: "North Kryta Province", from: "Lion's Arch", what: "Many Caromi of low levels in the field in the south-west." },
  ],
  "Pillaged Goods": [
    { map: "Holdings of Chokhin", from: "Jennur's Horde", isSolo: true, what: "Through Vehjin Mines to 14 giants: about 10 minutes with Spoil Victor, or 7 with Vow of Silence." },
    { map: "Vehjin Mines", from: "Basalt Grotto", what: "Groups of giants with 2 to 4 Hunting Minotaurs, so pull them apart. Leave out the Skree." },
  ],
  "Gold Crimson Skull Coin": [
    { map: "Haiju Lagoon", from: "Zen Daijun", what: "Four Crimson Skulls of high level in their camp, and some on the way there." },
    { map: "Panjiang Peninsula", from: "Tsumei Village", what: "Three bosses and four others of high level. Every second run gives a coin." },
  ],
  "Copper Crimson Skull Coin": [
    { map: "Panjiang Peninsula", from: "Tsumei Village", what: "Only Crimson Skulls are on the way, for about 3 coins." },
    { map: "Haiju Lagoon", from: "Zen Daijun", what: "Crimson Skulls, for about 1 coin." },
  ],
  "Jade Bracelet": [
    { map: "Xaquang Skyway", from: "Senji's Corner", what: "North and through the Undercity, then west. Only Jade Brotherhood are there." },
    { map: "Wajjun Bazaar", from: "The Marketplace", what: "West along the shore, and around the island in the north against the clock." },
  ],
  "Minotaur Horn": [
    { map: "Prophet's Path", from: "Heroes' Audience", what: "Over the teleporter in the north-east, for about 5 horns." },
    { map: "Elona Reach", what: "Many Minotaurs close to the beginning of the mission." },
  ],
  "Frosted Griffon Wing": [{ map: "Snake Dance", from: "Camp Rankor", what: "A large group of griffons along the south edge, right outside the outpost." }],
  "Silver Bullion Coin": [
    { map: "Lahtenda Bog", from: "Blacktide Den", isSolo: true, pvx: DECEMBER, what: "The corsairs, for 5 to 10 coins. Spirits work well." },
    { map: "Mehtani Keys", from: "Kodlonu Hamlet", what: "Along the edge of the map to the village of the corsairs at the shore in the south-east, past the Skales and plants." },
  ],
  Truffle: [{ map: "Melandru's Hope", from: "Brauer Academy", what: "Eight fast patrols in the south-east, each a Dredge Gatherer with a Fungal Wallow, and the boss Rot Foulbelly, for about 3 truffles. Bring something against conditions." }],
  "Skelk Claw": [{ map: "Verdant Cascades", from: "Umbral Grotto", what: "Groups of 3 or 4 Skelks, for 2 to 7 claws. They come close, so damage to all around works. Six at once are too many for somebody alone." }],
  "Dessicated Hydra Claw": [{ map: "Skyward Reach", from: "Augury Rock", isSolo: true, what: "East along the way in the north to the teleporter, and with the clock back: Hydras in groups of 2 to 4, for 4 to 8 claws. Bring something against knock-downs and fire." }],
  "Frigid Heart": [
    { map: "Ice Floe", from: "Marhan's Grotto", what: "Along the shore in the east with only Ice Imps, for 4 to 12 hearts." },
    { map: "Talus Chute", from: "Ice Caves of Sorrow", what: "Down the mountain and left at the bridge: larger groups of imps, for 2 to 6 hearts." },
  ],
  "Celestial Essence": [{ map: "Nahpui Quarter", isSolo: true, what: "The Tengu, and then the bosses Kaijun Don, Hai Jii and Kuonghsang with their Essences. Spirits against the Phoenix, and something that stops spells against Dragon and Turtle." }],
  "Phantom Residue": [
    { map: "The Underworld", what: "The ghosts of the Chaos Planes, or Smite Crawlers and Coldfire Nights in the Ice Wastes." },
    { map: "Varajar Fells", from: "Olafstead", what: "The quest A Good Deed brings Smite Crawlers and Tortured Spirits." },
  ],
  "Chunk of Drake Flesh": [
    { map: "Plains of Jarin", from: "Champion's Dawn", what: "Four Irontooth Drakes between Champion's Dawn and the Astralarium. They hit all around them." },
    { map: "Mehtani Keys", from: "Kodlonu Hamlet", what: "Irontooth Drakes in four places, past corsairs and Mandragors." },
    { map: "The Floodplain of Mahnkelon", from: "Moddok Crevice", what: "About six drakes, right outside the outpost." },
  ],
  "Glowing Heart": [
    { map: "North Kryta Province", from: "D'Alessio Seaboard", what: "Groups of 2 or 3 imps, for 1 or 2 hearts." },
    { map: "Stingray Strand", from: "Sanctum Cay", what: "Groups of Inferno Imps behind the first Lightning Drakes." },
  ],
  "Saurian Bone": [
    { map: "Riven Earth", from: "Rata Sum", what: "The raptor nestlings south of the cave of Rekoff Broodmother, such as with Hundred Blades and Mark of Pain." },
    { map: "Sparkfly Swamp", from: "Gadd's Encampment", what: "Patrols of raptors on the way to the Bloodstone Caves." },
  ],
  "Behemoth Hide": [
    { map: "Wilderness of Bahdza", from: "Dzagonur Bastion", what: "South to small groups of Behemoths." },
    { map: "Vehjin Mines", from: "Jennur's Horde", what: "North to a place full of Behemoths. The boss Marobeh Sharptail is on the way." },
  ],
  "Luminous Stone": [{ map: "Arkjok Ward", from: "Yohlon Haven", what: "About 25 groups of 3 to 5 Mandragors, for 4 or 5 stones. Beetle Queens heal others close to them." }],
  "Intricate Grawl Necklace": [{ map: "Witman's Folly", from: "Port Sledge", what: "In the whole west there is nobody but grawl." }],
  "Gold Doubloon": [{ map: "Barbarous Shore", from: "Camp Hojanu", what: "South-west to Commander Wahli and three other bosses of the corsairs." }],
  "Shriveled Eye": [
    { map: "Prophet's Path", from: "Augury Rock", what: "Storm Kin, for 4 or 5 eyes each time." },
    { map: "Salt Flats", from: "Seeker's Passage", what: "Groups of Storm Kin right outside the outpost." },
  ],
  "Keen Oni Talon": [
    { map: "Silent Surf", from: "Seafarer's Rest", what: "Through the gap in the wall and south: 3 or 4 Oni appear at a pit. It takes about a minute." },
    { map: "Rhea's Crater", from: "The Aurios Mines", what: "About 23 Oni in 15 minutes for a party of four, for 1 or 2 talons." },
  ],
  "Hardened Hump": [{ map: "Nebo Terrace", from: "Bergen Hot Springs", isSolo: true, what: "Gypsie Ettins in groups of 2 or 3, with Tengu and Skales around. It is harder during War in Kryta." }],
  "Naga Hide": [{ map: "Panjiang Peninsula", from: "Tsumei Village", what: "North and then west around Lake Puang. Some Naga come out of the water." }],
  "Stormy Eye": [{ map: "Pockmark Flats", from: "Serenity Temple", what: "Groups of Storm Riders with little armor, for five eyes or more. Something to run faster helps." }],
  "Skree Wing": [{ map: "Forum Highlands", from: "Jennur's Horde", isSolo: true, what: "Groups of Harpies, as long as the quest Desperate Measures is not finished. Alone, take those without Griffons." }],
  "Soul Stone": [{ map: "Raisu Palace", what: "The Shiro'ken along the way. Groups without elementalists are easy." }],
  "Spiked Crest": [{ map: "Stingray Strand", from: "Sanctum Cay", isSolo: true, what: "The Lightning Drakes at the shore. One skill that heals is enough, but not every run gives a crest." }],
  "Dragon Root": [
    { map: "Drazach Thicket", from: "Saint Anjeka's Shrine", what: "Three groups of four Dragon Mosses appear with the quest A New Escort. Pull them while spells cannot hit you, and back away from the Wardens." },
    { map: "Pongmei Valley", from: "Maatu Keep", what: "Along the west edge towards Tanglewood Copse, with Undergrowths and Dragon Mosses." },
  ],
  "Berserker Horn": [{ map: "Bjora Marches", from: "Longeye's Ledge", what: "About 9 groups of Berserking Bisons, Wendigos, Minotaurs and Aurochs, for 7 or 8 horns. Interrupt the Aurochs of the last group." }],
  "Behemoth Jaw": [{ map: "Dry Top", from: "Henge of Denravi", what: "Through Tangle Root, and then right: two and three Root Behemoths with nobody else around." }],
  "Skale Fin": [
    { map: "Issnur Isles", from: "Beknur Harbor", what: "Groups of Skales in the shallow water south and east of the outpost." },
    { map: "Fahranur, The First City", from: "Jokanur Diggings", what: "Skales of level 2 opposite the entrance." },
    { map: "Zehlon Reach", from: "The Astralarium", what: "West past two groups of insects." },
  ],
  "Forest Minotaur Horn": [
    { map: "The Black Curtain", from: "Temple of the Ages", what: "South to the exit to Kessex Peak with 12 to 18 Minotaurs, and 6 to 10 more in the east." },
    { map: "Talmark Wilderness", from: "Temple of the Ages", what: "Many Minotaurs, for about 8 horns." },
  ],
  "Putrid Cyst": [{ map: "Shenzun Tunnels", from: "Sunjiang District", what: "The south, then north-west to the water, back east, and the south-west in the end." }],
  "Jade Mandible": [{ map: "Prophet's Path", from: "The Amnoon Oasis", what: "All to the first teleporter, with about 32 Jade Scarabs. Bring something against conditions." }],
  "Maguuma Mane": [
    { map: "Silverwood", from: "Quarrel Falls", what: "Groups of 2 or 3 centaurs. Kill the Maguuma Protectors first. Bosses can drop up to four manes." },
    { map: "Ettin's Back", from: "Ventari's Refuge", what: "Left from the exit, towards Reed Bog." },
  ],
  "Skull Juju": [{ map: "The Eternal Grove", from: "Vasburg Armory", what: "The groups without a boss, and The Scar Eater and The Time Eater." }],
  "Mandragor Swamproot": [{ map: "Lahtenda Bog", from: "Blacktide Den", what: "South and south-west, for 2 roots." }],
  "Weaver Leg": [{ map: "Riven Earth", from: "Vlox's Falls", what: "Right north-west of the gate to Arbor Bay." }],
  "Topaz Crest": [{ map: "Diviner's Ascent", from: "Elona Reach", what: "The Sand Drakes of the whole map, for 1 to 4 crests. Something to run faster helps." }],
  "Rot Wallow Tusk": [{ map: "Pongmei Valley", from: "Maatu Keep", what: "Two ritualists with spirits, you and a hero, against the Rot Wallows." }],
  "Frostfire Fang": [{ map: "Anvil Rock", from: "Ice Tooth Cave", isSolo: true, what: "20 Frostfire Dryders with two bosses, for 3 to 6 fangs. Any serious build can do it. Leave out the first Minotaur." }],
  "Demonic Relic": [{ map: "Nightfallen Jahai", from: "Gate of Torment", what: "The quest Breaking the Broken brings several waves of demons. Give it up after the last one, and take it again." }],
  "Abnormal Seed": [{ map: "The Black Curtain", from: "Temple of the Ages", what: "The Reed Stalkers right outside the outpost. Begin again if Peacekeepers of War in Kryta are there." }],
  "Forgotten Seal": [{ map: "Vulture Drifts", from: "Dunes of Despair", what: "The easiest and fastest place for it, right outside the outpost." }],
  "Mossy Mandible": [
    { map: "Reed Bog", from: "Ventari's Refuge", what: "30 to 35 Moss Scarabs behind Ettin's Back, for 2 to 10 mandibles." },
    { map: "The Wilds", what: "The Moss Scarabs of the mission, from the centaurs of the bonus to the clearing with a boss." },
  ],
  "Cobalt Talon": [{ map: "Vehjin Mines", from: "Jennur's Horde", what: "The cobalt beasts, among them Behemoths." }],
  "Maguuma Spider Web": [{ map: "The Wilds", what: "Two groups of three spiders at the beginning of the mission, and 12 to 15 in 5 minutes on the way to the waterfall at Majesty's Rest." }],
  "Forgotten Trinket Box": [{ map: "Minister Cho's Estate", from: "Ran Musu Gardens", what: "All the sickened of the area, for many boxes in one run." }],
  "Sandblasted Lodestone": [{ map: "Joko's Domain", from: "Basalt Grotto", what: "Groups of Shambling Mesas and Sandstorm Crags, right outside the outpost." }],
  "Black Pearl": [{ map: "Archipelagos", from: "Cavalon", what: "10 groups of Creeping Carps, Irukandjis and Scuttle Fish in the north." }],
  "Insect Carapace": [{ map: "Marga Coast", from: "Yohlon Haven", what: "5 groups of 4 insects, right outside the outpost." }],
  "Mergoyle Skull": [{ map: "Scoundrel's Rise", from: "Gates of Kryta", what: "The Mergoyles outside the outpost." }],
  "Decayed Orr Emblem": [{ map: "Gates of Kryta", isSolo: true, what: "The Ghouls and Hellhounds of the mission, and Warlocks who raise minions. Holy damage helps." }],
  "Guardian Moss": [{ map: "Pongmei Valley", from: "Boreas Seabed", what: "Six Island Guardians, and three of them are right outside the outpost." }],
  "Amphibian Tongue": [
    { map: "Magus Stones", from: "Rata Sum", what: "Heket in the corners in the north-west and south-west." },
    { map: "Sparkfly Swamp", from: "Gadd's Encampment", what: "Heket in the west." },
  ],
  "Alpine Seed": [
    { map: "Ice Caves of Sorrow", isSolo: true, what: "About ten Pinesouls in the mission, with Ice Imps and Mursaat. The fewer you are, the more each of you gets." },
    { map: "Frozen Forest", from: "Copperhammer Mines", what: "Four Pinesoul bosses, each time others, and Azure Shadows in threes." },
  ],
  "Tangled Seed": [{ map: "Ettin's Back", from: "Aurora Glade", what: "30 to 40 Thorn Stalkers from the outpost to the first boss, and then south to the exit to Dry Top." }],
  "Stolen Supplies": [{ map: "Jaya Bluffs", from: "Seitung Harbor", what: "About 30 yetis, and the Sensali can be left out." }],
  "Iboga Petal": [{ map: "Plains of Jarin", from: "Kamadan, Jewel of Istan", what: "Along the edges of the map to the Astralarium." }],
  "Vermin Hide": [{ map: "Xaquang Skyway", from: "Senji's Corner", isSolo: true, what: "Vermin in groups of 3 and 4, and three more groups close to the exit to Wajjun Bazaar. One ritualist with Signet of Spirits is enough." }],
  "Bottle of Vabbian Wine": [{ map: "Vehtendi Valley", from: "Yahnur Market", what: "Jarimiya the Unmerciful always drops one. Let heroes kill the others of the group, and leave them out of compass range for the boss, so that the bottle is yours." }],
};
