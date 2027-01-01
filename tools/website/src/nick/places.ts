// Where Nicholas the Traveler stands on each of his maps, and how we know it.

import type { Point } from "../route-planner/way";

/**
 * By the number of the map. The wiki only has pictures of the world map with his place on them. On those, the resurrection shrines and exits are
 * at known places of ours, which gives the scale and then his place: on Maishang Hills three shrines fit to within 50.
 */
const FROM_PICTURES: Readonly<Record<number, Point>> = {
  199: [9516, 5994], // Maishang Hills
};

/** Where the farms of Py4GW Reforged go to him, its commit `f952d91`: only the places, see decision 897. */
const FROM_PY4GW: Readonly<Record<number, Point>> = {
  59: [12372, -3455], // Nebo Terrace
  63: [1246, 9108], // Stingray Strand
  91: [-7176, -2448], // Snake Dance
  95: [-3594, -6713], // Witman's Folly
  108: [-4510, -6737], // The Scar
  113: [-5708, 7174], // Prophet's Path
  115: [12782, -15481], // Skyward Reach
  203: [10841, 12239], // Silent Surf
  205: [-984, -2503], // Morostav Trail
  375: [-5203, -2907], // Barbarous Shore
  404: [-7861, 11116], // Wilderness of Bahdza
  486: [17642, -4355], // Issnur Isles
  488: [650, -3253], // Mehtani Keys
  501: [20934, -6074], // Riven Earth
  513: [-3113, -5962], // Drakkar Lake
  566: [-5368, -13457], // Verdant Cascades
};

export const PLACES: Readonly<Record<number, Point>> = { ...FROM_PY4GW, ...FROM_PICTURES };
