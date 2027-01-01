"""What Nicholas the Traveler wants in each week, where he is then, and where players farm it.

https://wiki.guildwars.com/wiki/Nicholas_the_Traveler: the list begins again after its last week, and a week begins on Monday at 15:00 UTC.
The same lists as on the page "Nicholas" of the website, in tools/website/src/nick, where a test compares them: weeks.ts, places.ts with
where the places are from, and known.ts with what the farms are like.
"""

from typing import NamedTuple

WEEK = 7 * 24 * 60 * 60
# Monday, 2024-07-08, 15:00 UTC, when the first week of the list last began
FROM = 1_720_450_800
# https://wiki.guildwars.com/wiki/Gift_of_the_Traveler: for each account and week
MOST_GIFTS = 5


class Week(NamedTuple):
    item: str
    # Its number in the game
    model: int
    # For one gift
    amount: int
    # Where he is
    map: int
    map_name: str


def number_at(seconds):
    """Counts the weeks since the list began. `seconds` is as from time.time()."""
    return int((seconds - FROM) // WEEK)


def week_at(seconds):
    return WEEKS[number_at(seconds) % len(WEEKS)]


def seconds_left(seconds):
    """Until he goes to the next place."""
    return WEEK - (seconds - FROM) % WEEK


# Where he stands, by the map, as far as that is known
PLACES = {
    59: (12372, -3455),  # Nebo Terrace
    63: (1246, 9108),  # Stingray Strand
    91: (-7176, -2448),  # Snake Dance
    95: (-3594, -6713),  # Witman's Folly
    108: (-4510, -6737),  # The Scar
    113: (-5708, 7174),  # Prophet's Path
    115: (12782, -15481),  # Skyward Reach
    199: (9516, 5994),  # Maishang Hills
    203: (10841, 12239),  # Silent Surf
    205: (-984, -2503),  # Morostav Trail
    375: (-5203, -2907),  # Barbarous Shore
    404: (-7861, 11116),  # Wilderness of Bahdza
    486: (17642, -4355),  # Issnur Isles
    488: (650, -3253),  # Mehtani Keys
    501: (20934, -6074),  # Riven Earth
    513: (-3113, -5962),  # Drakkar Lake
    566: (-5368, -13457),  # Verdant Cascades
}

# Maps on which players farm it, by the item, the best one first. Without missions
KNOWN = {
    "Roaring Ether Heart": [419],  # The Mirror of Lyss
    "Leathery Claw": [105],  # Dragon's Gullet
    "Azure Crest": [202],  # Rhea's Crater
    "Jotun Pelt": [513],  # Drakkar Lake
    "Heket Tongue": [382, 375],  # Gandara, the Moon Fortress, Barbarous Shore
    "Mountain Troll Tusk": [26],  # Talus Chute
    "Kournan Pendant": [379],  # Dejarin Estate
    "Singed Gargoyle Skull": [13],  # Diessa Lowlands
    "Dredge Incisor": [201, 210],  # Melandru's Hope, Ferndale
    "Stone Summit Badge": [99],  # Traveler's Vale
    "Krait Skin": [485],  # Arbor Bay
    "Inscribed Shard": [465, 439],  # Nightfallen Jahai, The Ruptured Heart
    "Feathered Scalp": [238],  # Sunqua Vale
    "Mummy Wrapping": [437],  # Joko's Domain
    "Shadowy Remnants": [18, 17],  # The Black Curtain, Talmark Wilderness
    "Geode": [419],  # The Mirror of Lyss
    "Fibrous Mandragor Root": [649],  # Grothmar Wardowns
    "Gruesome Ribcage": [105],  # Dragon's Gullet
    "Kraken Eye": [247],  # Boreas Seabed
    "Bog Skale Fin": [58],  # North Kryta Province
    "Sentient Spore": [395],  # Holdings of Chokhin
    "Ancient Eye": [41],  # Sage Lands
    "Copper Shilling": [432],  # Cliffs of Dohjok
    "Frigid Mandragor Husk": [499],  # Ice Cliff Chasms
    "Feathered Avicara Scalp": [26, 92],  # Talus Chute, Tasca's Demise
    "Quetzal Crest": [566],  # Verdant Cascades
    "Plague Idol": [239],  # Wajjun Bazaar
    "Azure Remains": [95, 26],  # Witman's Folly, Talus Chute
    "Mahgo Claw": [121],  # Perdition Rock
    "Mantid Pincer": [236, 313],  # Kinya Province, Saoshang Trail
    "Sentient Seed": [481],  # Fahranur, The First City
    "Stone Grawl Necklace": [651],  # Sacnoth Valley
    "Naga Skin": [198],  # Archipelagos
    "Ruby Djinn Essence": [446],  # The Alkali Pan
    "Thorny Carapace": [41, 44],  # Sage Lands, Ettin's Back
    "Roaring Ether Claw": [419],  # The Mirror of Lyss
    "Branch of Juni Berries": [371],  # Marga Coast
    "Shiverpeak Mane": [100],  # Deldrimor Bowl
    "Fetid Carapace": [107],  # Eastern Frontier
    "Moon Shell": [144],  # Gyala Hatchery
    "Massive Jawbone": [111, 108],  # Vulture Drifts, The Scar
    "Chromatic Scale": [625],  # Battledepths
    "Mursaat Token": [94],  # Ice Floe
    "Sentient Lodestone": [375, 379],  # Barbarous Shore, Dejarin Estate
    "Jungle Troll Tusk": [48, 45],  # Tangle Root, Reed Bog
    "Sapphire Djinn Essence": [446],  # The Alkali Pan
    "Stone Carving": [205, 244],  # Morostav Trail, Arborstone
    "Feathered Caromi Scalp": [63, 58],  # Stingray Strand, North Kryta Province
    "Pillaged Goods": [395, 397],  # Holdings of Chokhin, Vehjin Mines
    "Gold Crimson Skull Coin": [237, 235],  # Haiju Lagoon, Panjiang Peninsula
    "Jade Bracelet": [31, 239],  # Xaquang Skyway, Wajjun Bazaar
    "Minotaur Horn": [113],  # Prophet's Path
    "Frosted Griffon Wing": [91],  # Snake Dance
    "Silver Bullion Coin": [484, 488],  # Lahtenda Bog, Mehtani Keys
    "Truffle": [201],  # Melandru's Hope
    "Skelk Claw": [566],  # Verdant Cascades
    "Dessicated Hydra Claw": [115],  # Skyward Reach
    "Frigid Heart": [94, 26],  # Ice Floe, Talus Chute
    "Celestial Essence": [265],  # Nahpui Quarter
    "Phantom Residue": [72, 553],  # The Underworld, Varajar Fells
    "Glowing Heart": [58, 63],  # North Kryta Province, Stingray Strand
    "Saurian Bone": [501, 558],  # Riven Earth, Sparkfly Swamp
    "Behemoth Hide": [404, 397],  # Wilderness of Bahdza, Vehjin Mines
    "Luminous Stone": [380],  # Arkjok Ward
    "Intricate Grawl Necklace": [95],  # Witman's Folly
    "Gold Doubloon": [375],  # Barbarous Shore
    "Shriveled Eye": [113, 114],  # Prophet's Path, Salt Flats
    "Keen Oni Talon": [203, 202],  # Silent Surf, Rhea's Crater
    "Hardened Hump": [59],  # Nebo Terrace
    "Naga Hide": [235],  # Panjiang Peninsula
    "Stormy Eye": [104],  # Pockmark Flats
    "Skree Wing": [399],  # Forum Highlands
    "Soul Stone": [233],  # Raisu Palace
    "Spiked Crest": [63],  # Stingray Strand
    "Dragon Root": [195, 211],  # Drazach Thicket, Pongmei Valley
    "Berserker Horn": [482],  # Bjora Marches
    "Behemoth Jaw": [47],  # Dry Top
    "Forest Minotaur Horn": [18, 17],  # The Black Curtain, Talmark Wilderness
    "Putrid Cyst": [197],  # Shenzun Tunnels
    "Jade Mandible": [113],  # Prophet's Path
    "Maguuma Mane": [43, 44],  # Silverwood, Ettin's Back
    "Skull Juju": [128],  # The Eternal Grove
    "Mandragor Swamproot": [484],  # Lahtenda Bog
    "Bottle of Vabbian Wine": [406],  # Vehtendi Valley
    "Weaver Leg": [501],  # Riven Earth
    "Topaz Crest": [110],  # Diviner's Ascent
    "Rot Wallow Tusk": [211],  # Pongmei Valley
    "Frostfire Fang": [89],  # Anvil Rock
    "Demonic Relic": [465],  # Nightfallen Jahai
    "Abnormal Seed": [18],  # The Black Curtain
    "Diamond Djinn Essence": [413],  # The Hidden City of Ahdashim
    "Forgotten Seal": [111],  # Vulture Drifts
    "Copper Crimson Skull Coin": [235, 237],  # Panjiang Peninsula, Haiju Lagoon
    "Mossy Mandible": [45],  # Reed Bog
    "Cobalt Talon": [397],  # Vehjin Mines
    "Forgotten Trinket Box": [245],  # Minister Cho's Estate
    "Sandblasted Lodestone": [437],  # Joko's Domain
    "Black Pearl": [198],  # Archipelagos
    "Insect Carapace": [371],  # Marga Coast
    "Mergoyle Skull": [54],  # Scoundrel's Rise
    "Water Djinn Essence": [386, 488],  # Turai's Procession, Mehtani Keys
    "Guardian Moss": [211],  # Pongmei Valley
    "Amphibian Tongue": [569, 558],  # Magus Stones, Sparkfly Swamp
    "Alpine Seed": [98],  # Frozen Forest
    "Tangled Seed": [44],  # Ettin's Back
    "Stolen Supplies": [196],  # Jaya Bluffs
    "Vermin Hide": [31],  # Xaquang Skyway
    "Mandragor Root": [380],  # Arkjok Ward
    "Chunk of Drake Flesh": [430, 488, 384],  # Plains of Jarin, Mehtani Keys, The Floodplain of Mahnkelon
    "Skale Fin": [486, 481, 483],  # Issnur Isles, Fahranur, The First City, Zehlon Reach
    "Iboga Petal": [430],  # Plains of Jarin
}

WEEKS = [
    Week("Roaring Ether Heart", 1662, 1, 419, "The Mirror of Lyss"),
    Week("Leathery Claw", 484, 3, 103, "Ascalon Foothills"),
    Week("Azure Crest", 844, 1, 227, "Unwaking Waters"),
    Week("Jotun Pelt", 27045, 1, 482, "Bjora Marches"),
    Week("Heket Tongue", 19199, 2, 379, "Dejarin Estate"),
    Week("Mountain Troll Tusk", 500, 5, 26, "Talus Chute"),
    Week("Vial of Ink", 944, 3, 197, "Shenzun Tunnels"),
    Week("Kournan Pendant", 1582, 3, 382, "Gandara, the Moon Fortress"),
    Week("Singed Gargoyle Skull", 480, 3, 13, "Diessa Lowlands"),
    Week("Dredge Incisor", 818, 3, 201, "Melandru's Hope"),
    Week("Stone Summit Badge", 502, 3, 92, "Tasca's Demise"),
    Week("Krait Skin", 27729, 3, 485, "Arbor Bay"),
    Week("Inscribed Shard", 1587, 2, 437, "Joko's Domain"),
    Week("Feathered Scalp", 836, 3, 238, "Sunqua Vale"),
    Week("Mummy Wrapping", 1583, 3, 444, "The Sulfurous Wastes"),
    Week("Shadowy Remnants", 441, 2, 18, "The Black Curtain"),
    Week("Ancient Kappa Shell", 856, 3, 241, "The Undercity"),
    Week("Geode", 1681, 1, 392, "Yatendi Canyons"),
    Week("Fibrous Mandragor Root", 27051, 2, 649, "Grothmar Wardowns"),
    Week("Gruesome Ribcage", 482, 3, 105, "Dragon's Gullet"),
    Week("Kraken Eye", 843, 2, 247, "Boreas Seabed"),
    Week("Bog Skale Fin", 443, 3, 54, "Scoundrel's Rise"),
    Week("Sentient Spore", 19198, 2, 373, "Sunward Marches"),
    Week("Ancient Eye", 464, 2, 41, "Sage Lands"),
    Week("Copper Shilling", 1577, 3, 432, "Cliffs of Dohjok"),
    Week("Frigid Mandragor Husk", 27042, 3, 548, "Norrhart Domains"),
    Week("Bolt of Linen", 926, 3, 99, "Traveler's Vale"),
    Week("Charr Carving", 423, 3, 106, "Flame Temple Corridor"),
    Week("Red Iris Flower", 2994, 3, 101, "Regent Valley"),
    Week("Feathered Avicara Scalp", 498, 3, 96, "Mineral Springs"),
    Week("Margonite Mask", 1581, 2, 443, "Poisoned Outcrops"),
    Week("Quetzal Crest", 27039, 2, 572, "Alcazia Tangle"),
    Week("Plague Idol", 805, 3, 239, "Wajjun Bazaar"),
    Week("Azure Remains", 496, 2, 97, "Dreadnought's Drift"),
    Week("Mandragor Root Cake", 19170, 1, 380, "Arkjok Ward"),
    Week("Mahgo Claw", 513, 1, 121, "Perdition Rock"),
    Week("Mantid Pincer", 829, 5, 313, "Saoshang Trail"),
    Week("Sentient Seed", 1601, 3, 481, "Fahranur, The First City"),
    Week("Stone Grawl Necklace", 27053, 2, 651, "Sacnoth Valley"),
    Week("Herring", 26502, 1, 61, "Twin Serpent Lakes"),
    Week("Naga Skin", 848, 3, 200, "Mount Qinkai"),
    Week("Gloom Seed", 523, 1, 46, "The Falls"),
    Week("Charr Hide", 225, 1, 102, "The Breach"),
    Week("Ruby Djinn Essence", 19187, 1, 446, "The Alkali Pan"),
    Week("Thorny Carapace", 467, 2, 60, "Majesty's Rest"),
    Week("Bone Charm (trophy)", 811, 3, 202, "Rhea's Crater"),
    Week("Modniir Mane", 27043, 3, 553, "Varajar Fells"),
    Week("Superb Charr Carving", 27052, 3, 647, "Dalada Uplands"),
    Week("Roll of Parchment", 951, 5, 246, "Zen Daijun"),
    Week("Roaring Ether Claw", 1629, 2, 394, "Garden of Seborhin"),
    Week("Branch of Juni Berries", 19194, 3, 240, "Bukdek Byway"),
    Week("Shiverpeak Mane", 488, 3, 100, "Deldrimor Bowl"),
    Week("Fetid Carapace", 479, 3, 107, "Eastern Frontier"),
    Week("Moon Shell", 1009, 2, 144, "Gyala Hatchery"),
    Week("Massive Jawbone", 452, 1, 112, "The Arid Sea"),
    Week("Chromatic Scale", 27069, 1, 499, "Ice Cliff Chasms"),
    Week("Mursaat Token", 462, 3, 94, "Ice Floe"),
    Week("Sentient Lodestone", 1619, 1, 377, "Bahdok Caverns"),
    Week("Jungle Troll Tusk", 471, 3, 48, "Tangle Root"),
    Week("Sapphire Djinn Essence", 19188, 1, 402, "Resplendent Makuun"),
    Week("Stone Carving", 820, 1, 244, "Arborstone"),
    Week("Feathered Caromi Scalp", 444, 3, 58, "North Kryta Province"),
    Week("Pillaged Goods", 1663, 1, 395, "Holdings of Chokhin"),
    Week("Gold Crimson Skull Coin", 807, 1, 237, "Haiju Lagoon"),
    Week("Jade Bracelet", 809, 3, 269, "Tahnnakai Temple"),
    Week("Minotaur Horn", 455, 2, 113, "Prophet's Path"),
    Week("Frosted Griffon Wing", 493, 2, 91, "Snake Dance"),
    Week("Silver Bullion Coin", 1579, 2, 488, "Mehtani Keys"),
    Week("Truffle", 813, 1, 205, "Morostav Trail"),
    Week("Skelk Claw", 27040, 3, 566, "Verdant Cascades"),
    Week("Dessicated Hydra Claw", 454, 2, 108, "The Scar"),
    Week("Frigid Heart", 494, 3, 93, "Spearhead Peak"),
    Week("Celestial Essence", 855, 3, 265, "Nahpui Quarter"),
    Week("Phantom Residue", 474, 1, 90, "Lornar's Pass"),
    Week("Drake Kabob", 17060, 1, 486, "Issnur Isles"),
    Week("Amber Chunk", 6532, 3, 210, "Ferndale"),
    Week("Glowing Heart", 439, 2, 63, "Stingray Strand"),
    Week("Saurian Bone", 27035, 5, 501, "Riven Earth"),
    Week("Behemoth Hide", 1675, 2, 404, "Wilderness of Bahdza"),
    Week("Luminous Stone", 1660, 1, 448, "Crystal Overlook"),
    Week("Intricate Grawl Necklace", 499, 3, 95, "Witman's Folly"),
    Week("Jadeite Shard", 6533, 3, 232, "Shadow's Passage"),
    Week("Gold Doubloon", 1578, 1, 375, "Barbarous Shore"),
    Week("Shriveled Eye", 446, 2, 115, "Skyward Reach"),
    Week("Icy Lodestone", 424, 2, 87, "Icedome"),
    Week("Keen Oni Talon", 847, 1, 203, "Silent Surf"),
    Week("Hardened Hump", 435, 2, 59, "Nebo Terrace"),
    Week("Pile of Elemental Dust", 27050, 2, 513, "Drakkar Lake"),
    Week("Naga Hide", 832, 3, 235, "Panjiang Peninsula"),
    Week("Spiritwood Plank", 956, 3, 27, "Griffon's Mouth"),
    Week("Stormy Eye", 477, 1, 104, "Pockmark Flats"),
    Week("Skree Wing", 1610, 3, 399, "Forum Highlands"),
    Week("Soul Stone", 852, 3, 233, "Raisu Palace"),
    Week("Spiked Crest", 434, 1, 53, "Tears of the Fallen"),
    Week("Dragon Root", 819, 1, 195, "Drazach Thicket"),
    Week("Berserker Horn", 27046, 3, 546, "Jaga Moraine"),
    Week("Behemoth Jaw", 465, 1, 42, "Mamnoon Lagoon"),
    Week("Bowl of Skalefin Soup", 17061, 1, 483, "Zehlon Reach"),
    Week("Forest Minotaur Horn", 440, 2, 64, "Kessex Peak"),
    Week("Putrid Cyst", 827, 3, 256, "Sunjiang District"),
    Week("Jade Mandible", 457, 2, 114, "Salt Flats"),
    Week("Maguuma Mane", 466, 2, 43, "Silverwood"),
    Week("Skull Juju", 814, 1, 128, "The Eternal Grove"),
    Week("Mandragor Swamproot", 1671, 3, 484, "Lahtenda Bog"),
    Week("Bottle of Vabbian Wine", 19173, 1, 406, "Vehtendi Valley"),
    Week("Weaver Leg", 27037, 2, 569, "Magus Stones"),
    Week("Topaz Crest", 450, 1, 110, "Diviner's Ascent"),
    Week("Rot Wallow Tusk", 842, 2, 211, "Pongmei Valley"),
    Week("Frostfire Fang", 489, 2, 89, "Anvil Rock"),
    Week("Demonic Relic", 1580, 1, 439, "The Ruptured Heart"),
    Week("Abnormal Seed", 442, 2, 17, "Talmark Wilderness"),
    Week("Diamond Djinn Essence", 19186, 1, 413, "The Hidden City of Ahdashim"),
    Week("Forgotten Seal", 459, 2, 111, "Vulture Drifts"),
    Week("Copper Crimson Skull Coin", 806, 5, 236, "Kinya Province"),
    Week("Mossy Mandible", 469, 3, 44, "Ettin's Back"),
    Week("Enslavement Stone", 532, 2, 191, "Grenth's Footprint"),
    Week("Elonian Leather Square", 943, 5, 369, "Jahai Bluffs"),
    Week("Cobalt Talon", 1609, 2, 397, "Vehjin Mines"),
    Week("Maguuma Spider Web", 234, 1, 45, "Reed Bog"),
    Week("Forgotten Trinket Box", 825, 5, 245, "Minister Cho's Estate"),
    Week("Icy Hump", 490, 3, 88, "Iron Horse Mine"),
    Week("Sandblasted Lodestone", 1584, 1, 441, "The Shattered Ravines"),
    Week("Black Pearl", 841, 3, 198, "Archipelagos"),
    Week("Insect Carapace", 1617, 3, 371, "Marga Coast"),
    Week("Mergoyle Skull", 436, 3, 62, "Watchtower Coast"),
    Week("Decayed Orr Emblem", 504, 3, 56, "Cursed Lands"),
    Week("Tempered Glass Vial", 939, 5, 209, "Mourning Veil Falls"),
    Week("Scorched Lodestone", 486, 3, 33, "Old Ascalon"),
    Week("Water Djinn Essence", 19189, 1, 386, "Turai's Procession"),
    Week("Guardian Moss", 849, 1, 199, "Maishang Hills"),
    Week("Dwarven Ale", 5585, 6, 384, "The Floodplain of Mahnkelon"),
    Week("Amphibian Tongue", 27036, 2, 558, "Sparkfly Swamp"),
    Week("Alpine Seed", 497, 2, 98, "Frozen Forest"),
    Week("Tangled Seed", 468, 2, 47, "Dry Top"),
    Week("Stolen Supplies", 840, 3, 196, "Jaya Bluffs"),
    Week("Pahnai Salad", 17062, 1, 430, "Plains of Jarin"),
    Week("Vermin Hide", 853, 3, 31, "Xaquang Skyway"),
]
