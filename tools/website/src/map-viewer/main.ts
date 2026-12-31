import initSqlJs from "sql.js";
import wasm from "sql.js/dist/sql-wasm.wasm?url";
import { putBar } from "../site/bar";
import { slugOf, type MapOf } from "../site/data";
import { load as loadData } from "../site/load";
import { loadMeasured, loadOverview } from "../measured/measured";
import { keep, readKept } from "../site/kept";
import { linkTo, readNow, remember, setAddress, setNow } from "../site/now";
import { CAMPAIGNS } from "../site/quests";
import { capital, LETTERS } from "../site/words";
import { inMap, isIn, type Area } from "./continent";
import { planesAt } from "./ground";
import { areaAt } from "./picture";
import { AMBUSHES, ambushLayers, ambushOf } from "./ambush";
import { FOES, foeLayerOf, foeLayers, isMission } from "./missions";
import { foeKinds, type FoeKind } from "./foes";
import { download } from "../site/download";
import { Loading } from "./loading";
import { Heatmaps } from "./heat";
import { TITLES } from "../heat/words";
import { moreAbout } from "./more";
import { aboutMap, foesElsewhere, titleOfMap, type MapEntry } from "./names";
import { Picker } from "./picker";
import { COLORS, HEXAGON, LAYERS, OUTPOST_ICONS, OUTPOST_LAYERS, areaName, exitName, groupName, View, type Layer, type Place } from "./view";
import { kinds, lookOf, marksOf, QUESTS, questLayers } from "./kinds";
import { OUTPOSTS, OUTPOST_KINDS, type OutpostKind } from "./outposts";
import { questsOf, type Told } from "./quests";
import { CLASSES, canBegin, wayOf } from "./story";
import { waresOf, type List } from "./wares";
import { World, type Foe, type GameMap, type Group, type Point } from "./world";

const get = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const canvas = get<HTMLCanvasElement>("view");
const tip = get("tip");
const details = get("details");

let world: World | undefined;
let map: GameMap | undefined;

/** The key of what is open or opening: the number of a map or the key of a continent. */
let current = "";
/** Another mode in the bar shows only the foes of that mode. */
let lastMode = readNow().mode;
const picker = new Picker(get<HTMLInputElement>("map"), get("maps"), (key) => {
  openSheet("none");
  void show(key);
});

/** Text from the database is only ever set as text, never as HTML. */
function element(tag: string, text = "", name = ""): HTMLElement {
  const made = document.createElement(tag);
  made.textContent = text;
  made.className = name;
  return made;
}

const LENGTHS = [10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000];
const view = new View(canvas, get<HTMLCanvasElement>("scene"), get("land"), (zoom) => {
  const length = LENGTHS.findLast((l) => l * zoom <= 150) ?? 10;
  const bar = get("bar");
  bar.style.width = `${length * zoom}px`;
  bar.textContent = `${length}`;
});

/** The list of the hottest places goes with it. */
const heatmaps = new Heatmaps(get("heat"), lastMode, (paint) => {
  view.paint = paint;
  view.redraw();
  if (map) listPlaces(map);
});

// Opening the database

/** Of the opened database. */
let maps: MapEntry[] = [];
/** The same with their parts of an address. Only the website has them, and without them the numbers do. */
let known: MapOf[] = [];
/** All files opened so far. A new one takes the place of an older one of the same kind. */
let files: Uint8Array[] = [];

const loading = new Loading(get("loading"));

/** `read` gives the new files. While there is no map yet, `loading` shows how far it is. */
async function open(read: () => Promise<Uint8Array[]>) {
  try {
    get("open").hidden = true;
    const added = await read();
    const all = [...files, ...added];
    await loading.start("unpack");
    world = World.open(await initSqlJs({ locateFile: () => wasm }), all);
    files = all;
    maps = world.maps();
    if (maps.length === 0) throw new Error("There is no map in this database yet.");
    known = await loadData("maps").then((it) => it.maps, () => []);
    loading.finish("unpack");
    await loading.start("draw");
    const single = (hasGround: boolean, group: string) =>
      maps.filter((m) => m.hasGround === hasGround).map((m) => ({ key: String(m.id), name: m.name, about: aboutMap(m), group }));
    const continents = world.continents();
    picker.set([
      ...continents.map(({ name, key }) => ({ key, name, about: "whole continent", group: "Whole continents" })),
      ...single(true, "With ground"),
      ...single(false, "Only places"),
    ]);
    listContinents(continents);
    hasStory = world.mainQuests().length > 0;
    get("story-open").hidden = get("story-tab").hidden = !hasStory;
    const isDeep = new URLSearchParams(location.search).get("view") === "3d";
    setAddress({ view: null });
    await show(wanted() ?? String((maps.find((m) => m.hasGround) ?? maps[0]!).id));
    // From the page of an item, a foe and so on
    if (isDeep && view.hasHeights) {
      view.setDeep(true);
      listViews();
    }
  } catch (error) {
    ask(error instanceof Error ? error.message : String(error));
  }
  loading.end();
}

let hasStory = false;

function listContinents(continents: { name: string; key: string }[]) {
  get("continents").replaceChildren(...continents.map(({ name, key }) => {
    const button = element("button", name, "button") as HTMLButtonElement;
    button.type = "button";
    button.dataset.key = key;
    button.addEventListener("click", () => void show(key));
    return button;
  }));
}

/** The key of the map or the continent that the address asks for, such as `?map=wajjun-bazaar`. Older ones have the key after a `#`. */
function wanted(): string | undefined {
  const asked = location.hash.slice(1) || (new URLSearchParams(location.search).get("map") ?? readNow().map ?? "");
  const map = known.find(({ slug }) => slug === asked);
  const key = map ? String(map.id) : decodeURIComponent(asked);
  return picker.has(key) ? key : undefined;
}

/** Puts it into the address, and tells the bar and the other pages. A continent is no map for them. */
function tellMap(key: string) {
  const slug = known.find(({ id }) => String(id) === key)?.slug;
  if (location.hash) history.replaceState(null, "", location.pathname + location.search);
  setAddress({ map: slug ?? key });
  if (slug && slug !== readNow().map) setNow({ map: slug });
  const { name } = maps.find(({ id }) => String(id) === key) ?? world?.continents().find((it) => it.key === key) ?? { name: "" };
  if (name) remember({ tool: "map-viewer", title: name, note: "map viewer", link: linkTo("map-viewer", null, { map: slug ?? key }) });
}

function ask(why: string) {
  get("open-why").textContent = why;
  get("open").hidden = false;
}

// Showing a map

/** `key` is the number of a map or the key of a continent. */
async function show(key: string) {
  const from = world;
  if (!from) return;
  current = key;
  picker.show(key);
  for (const button of get("continents").querySelectorAll<HTMLElement>("button")) button.setAttribute("aria-pressed", String(button.dataset.key === key));
  tellMap(key);
  const continent = from.continents().find((c) => c.key === key);
  const next = continent ? from.loadContinent(continent) : await from.load(Number(key));
  // Another one was chosen in the meantime
  if (world !== from || current !== key) return;
  map = next;
  view.show(next, continent?.key ?? null);
  const elsewhere = next.id === null ? [] : foesElsewhere(next.id, maps);
  get("about").textContent = [aboutOf(next), elsewhere.length > 0 ? "No foes are recorded here, but on the same ground:" : ""].join(" ").trim();
  get("elsewhere").replaceChildren(...elsewhere.map(opener));
  showWhat(maps.find(({ id }) => id === next.id));
  listViews();
  choose(undefined);
  listLayers(next);
  listPlaces(next);
  void listMore(next);
  void heatmaps.show(next.id === null ? [] : from.recordedSpots(next.id), known.find(({ id }) => id === next.id)?.slug);
  keepTitle(next.name);
  if (!continent) {
    get("unpacking").hidden = true;
    return;
  }
  // The marks are there at once, and the ground comes one piece after the other
  loading.end();
  let count = 0;
  await from.unpackAreas(next, () => {
    view.redraw();
    get("unpacking").textContent = `Ground: ${count++} of ${next.areas.length} pieces`;
    get("unpacking").hidden = false;
    return map === next;
  });
  if (map === next) get("unpacking").hidden = true;
  view.redraw();
}

/** Says that a map is a mission, with the mark that it has on the others. */
function showWhat(entry: MapEntry | undefined) {
  const line = get("mission");
  const what = entry?.what ?? null;
  line.hidden = !isMission(what);
  line.replaceChildren(iconOfOutpost("mission"), element("span", what === "mission" ? "Mission" : "Mission outpost"));
}

function aboutOf(map: GameMap): string {
  if (map.areas.length > 0) return "Click on a map to open it. Come closer to see NPCs, shrines and all others. Foes are drawn where a visit was recorded, bosses from a list.";
  const about = [map.region ? `${map.region}.` : ""];
  if (map.pieces.size === 0) about.push("The ground of this map is not known, so only places are drawn.");
  else if (map.heights.size === 0) about.push("Its heights are not recorded, so there is no 3D view. Go there once with Record on.");
  else if (!map.recorded) about.push("Its ground comes from the files of the game, without the heights of bridges and stairs.");
  return about.join(" ").trim();
}

/** The button says what it changes to. */
function listViews() {
  const button = get<HTMLButtonElement>("deep");
  button.disabled = !view.hasHeights;
  button.textContent = view.isDeep ? "2D" : "3D";
  button.setAttribute("aria-label", view.isDeep ? "Show the map from above" : "Show the map in 3D");
  get("turning").hidden = !view.isDeep;
  get("walk").hidden = !map || map.id === null || map.pieces.size === 0;
}

const SETTINGS = "map-viewer";
/** Kept in this browser, so that the page looks the same the next time. */
const settings: { hidden: string[]; closed: string[]; profession: string | null; title: string | null } = { hidden: [], closed: [], profession: null, title: null };
Object.assign(settings, readKept(SETTINGS));
for (const layer of LAYERS) if (settings.hidden.includes(layer)) view.setShown(layer, false);
view.profession = CLASSES.find((one) => one === settings.profession) ?? null;

/** The loading screen names the map that was open the last time. */
function keepTitle(title: string) {
  settings.title = title;
  keepSettings();
}

function keepSettings() {
  settings.hidden = LAYERS.filter((layer) => !view.shown.has(layer));
  keep(SETTINGS, settings);
}

function switchLayers(layers: Layer[], on: boolean) {
  for (const layer of layers) view.setShown(layer, on);
  keepSettings();
  if (map) listLayers(map);
}

function iconOf({ color, icon }: { color: string; icon?: string }): Element {
  const space = "http://www.w3.org/2000/svg";
  const sign = document.createElementNS(space, "svg");
  sign.setAttribute("viewBox", "0 0 36 36");
  sign.setAttribute("class", "icon");
  const circle = document.createElementNS(space, "circle");
  for (const [name, value] of [["cx", "18"], ["cy", "18"], ["r", "18"], ["fill", color]] as const) circle.setAttribute(name, value);
  sign.append(circle);
  if (icon) {
    const path = document.createElementNS(space, "path");
    for (const [name, value] of [["d", icon], ["transform", "translate(6 6)"], ["fill", "#fff"], ["fill-rule", "evenodd"]] as const) path.setAttribute(name, value);
    sign.append(path);
  }
  return sign;
}

/** The marks of towns and outposts have corners, and that of a mission is round with a ring. */
function iconOfOutpost(kind: OutpostKind): Element {
  const sign = iconOf({ color: COLORS.outposts, icon: OUTPOST_ICONS[kind] });
  if (kind === "mission") {
    sign.classList.add("mission-icon");
    return sign;
  }
  const shape = document.createElementNS(sign.namespaceURI, "polygon");
  shape.setAttribute("points", HEXAGON.map(([x, y]) => `${18 + 18 * x},${18 + 18 * y}`).join(" "));
  shape.setAttribute("fill", COLORS.outposts);
  sign.firstChild?.replaceWith(shape);
  return sign;
}

function listLayers(map: GameMap) {
  const foes = (layer: Layer) => map.groups.filter((g) => foeLayerOf(g) === layer).reduce((sum, g) => sum + g.foes.length, 0);
  const rows: [Layer, string, number, string, string?][] = [
    ["exits", "Exits", map.exits.length, "exit"],
    ["doors", "Doors", map.doors.length, "door"],
    ...foeLayers.map((layer): [Layer, string, number, string] => [layer, FOES[layer].name, foes(layer), FOES[layer].isMission ? "foe in-mission" : "foe"]),
    ...ambushLayers.map((layer): [Layer, string, number, string] =>
      [layer, AMBUSHES[layer].name, map.groups.filter((g) => g.foes.some((foe) => ambushOf(foe) === layer)).length, "ambush"]),
    ["patrols", "Patrols", [...map.groups, ...map.npcs].filter(({ patrol }) => patrol.length > 1).length, "patrol"],
    ["bosses", "Bosses with an elite skill", map.bosses.length, "boss"],
    ["shrines", "Resurrection shrines", map.shrines.length, "shrine"],
    ["animals", "Animals", map.animals.length, "animal"],
    ["notes", "Notes", map.notes.length, "note"],
    ["beyond", "Ground out of reach", map.beyond.size, "beyond", `${Math.round(100 * shareBeyond(map))} %`],
  ];
  const npcs = new Map(kinds.map((kind) => [kind, 0]));
  const quests = new Map(questLayers.map((layer) => [layer, 0]));
  for (const npc of map.npcs) {
    npcs.set(npc.kind, npcs.get(npc.kind)! + 1);
    for (const layer of marksOf(npc, view.profession).layers) quests.set(layer, quests.get(layer)! + 1);
  }
  const isUsed = ([, count]: [Layer, number]) => count > 0;
  const row = (layer: Layer, name: string, count: string, sign: Element) => {
    const label = element("label", "", "layer");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = view.shown.has(layer);
    box.addEventListener("change", () => switchLayers([layer], box.checked));
    label.append(box, sign, element("span", name), element("b", count));
    return label;
  };
  const group = (name: string, layers: Layer[], content: HTMLElement[]) => {
    if (layers.length === 0) return [];
    const box = document.createElement("input");
    box.type = "checkbox";
    box.setAttribute("aria-label", `All: ${name}`);
    const on = layers.filter((layer) => view.shown.has(layer)).length;
    box.checked = on === layers.length;
    box.indeterminate = on > 0 && on < layers.length;
    box.addEventListener("change", () => switchLayers(layers, box.checked));
    const all = element("details", "", "layer-group") as HTMLDetailsElement;
    all.open = !settings.closed.includes(name);
    all.addEventListener("toggle", () => {
      settings.closed = settings.closed.filter((one) => one !== name).concat(all.open ? [] : [name]);
      keepSettings();
    });
    all.append(element("summary", name), ...content);
    const line = element("div", "", "layer-line");
    line.append(box, all);
    return [line];
  };
  const usedKinds = [...npcs].filter(isUsed);
  const usedOutposts = (Object.keys(OUTPOST_KINDS) as OutpostKind[])
    .map((kind) => ({ kind, layer: OUTPOST_LAYERS[kind], count: map.outposts.filter((outpost) => outpost.kind === kind).length }))
    .filter(({ count }) => count > 0);
  const hasQuests = map.npcs.some((npc) => marksOf(npc, null).layers.length > 0);
  const used = rows.filter(([, , count]) => count > 0);
  const every = element("h2", "Layers", "head");
  every.append(...([["All", true], ["None", false]] as const).map(([name, on]) => {
    const button = element("button", name) as HTMLButtonElement;
    button.setAttribute("aria-label", on ? "Show all layers" : "Hide all layers");
    button.type = "button";
    button.addEventListener("click", () => switchLayers(LAYERS, on));
    return button;
  }));
  const picked = element("div", "", "classes");
  picked.setAttribute("role", "group");
  picked.setAttribute("aria-label", "Signs only for one class");
  picked.append(...CLASSES.map((one) => {
    const button = element("button", LETTERS[one] ?? one, "button") as HTMLButtonElement;
    button.type = "button";
    button.title = `Only quests that a ${one} can do`;
    button.setAttribute("aria-label", button.title);
    button.setAttribute("aria-pressed", String(one === view.profession));
    // A second click shows those of all classes again
    button.addEventListener("click", () => {
      settings.profession = view.profession = one === view.profession ? null : one;
      keepSettings();
      view.redraw();
      listLayers(map);
    });
    return button;
  }));
  // The list is made new after each change, and should stay where it is
  const top = get("layers").querySelector(".body")?.scrollTop ?? 0;
  const body = element("div", "", "body");
  body.append(
    ...group("Towns and outposts", usedOutposts.map(({ layer }) => layer), usedOutposts.map(({ kind, layer, count }) =>
      row(layer, OUTPOST_KINDS[kind].name, String(count), iconOfOutpost(kind)))),
    ...group("NPCs", usedKinds.map(([kind]) => kind), usedKinds.map(([kind, count]) => row(kind, lookOf(kind).name, String(count), iconOf(lookOf(kind))))),
    ...group("NPCs with quests", hasQuests ? questLayers : [], [...questLayers.map((layer) => {
      const { name, sign, color, ink } = QUESTS[layer];
      const badge = element("i", sign, "sign quest-sign");
      badge.style.background = color;
      badge.style.color = ink;
      return row(layer, name, String(quests.get(layer)), badge);
    }), element("p", view.profession ? `Only for a ${view.profession}` : "Signs for one class"), picked]),
    ...group("Map", [...used.map(([layer]) => layer), "names"], [
      ...used.map(([layer, name, count, sign, written]) => row(layer, name, written ?? String(count), element("i", AMBUSHES[layer as keyof typeof AMBUSHES]?.sign ?? "", `sign ${sign}`))),
      row("names", "Names", "", element("i", "Aa", "sign names-sign")),
    ]),
  );
  get("layers").replaceChildren(every, body);
  body.scrollTop = top;
}

/** How a foe came that was not there from the beginning. */
function late({ x, y, player, wave }: Foe): string {
  if (wave > 0) return "Comes when others of its group are dead";
  if (!player) return "Only appeared when you were near";
  const away = Math.round(Math.hypot(player.x - x, player.y - y));
  return `Only appeared when you stood at ${player.x}, ${player.y}, ${away} away`;
}

/** How much of the ground cannot be reached, from 0 to 1. */
function shareBeyond({ pieces, beyond }: GameMap): number {
  let [all, out] = [0, 0];
  for (const [place, p] of pieces) {
    const area = ((p.top - p.bottom) * (p.topRight - p.topLeft + p.bottomRight - p.bottomLeft)) / 2;
    all += area;
    if (beyond.has(place)) out += area;
  }
  return all > 0 ? out / all : 0;
}

function listPlaces(map: GameMap) {
  const part = (title: string, count: number, ...content: HTMLElement[]) => {
    const all = element("details") as HTMLDetailsElement;
    const summary = element("summary", title);
    if (count > 0) summary.append(element("b", String(count)));
    // The long lists open with a click
    all.open = settings.closed.includes(`+${title}`) || (count <= LONG && !settings.closed.includes(title));
    all.addEventListener("toggle", () => {
      settings.closed = settings.closed.filter((one) => one !== title && one !== `+${title}`).concat(all.open ? (count > LONG ? [`+${title}`] : []) : [title]);
      keepSettings();
    });
    all.append(summary, ...content);
    return all;
  };
  const list = (title: string, places: Place[], after?: string) => {
    if (places.length === 0) return [];
    const items = element("ul");
    for (const place of places) {
      const button = element("button") as HTMLButtonElement;
      const about = shortOf(place);
      button.append(element("span", titleOf(place)), ...(about ? [element("small", about)] : []));
      button.type = "button";
      button.addEventListener("click", () => {
        if (place.kind === "area") view.frame(place.at);
        else view.goTo(place.at);
        choose(place);
      });
      const item = element("li");
      item.append(button);
      items.append(item);
    }
    return [part(title, places.length, ...(after ? [element("p", after)] : []), items)];
  };
  const put = (about: string, ...parts: HTMLElement[]) => {
    const head = element("h2", map.areas.length > 0 ? "On this continent" : "On this map", "head");
    head.append(element("small", about));
    const body = element("div", "", "body");
    body.append(...parts);
    get("places").replaceChildren(head, body);
  };
  const outposts = [...map.outposts].sort((a, b) => a.name.localeCompare(b.name)).map((at) => ({ kind: "outpost", at }) as const);
  if (map.areas.length > 0) {
    // Towns are in a list of their own
    const isLand = ({ maps }: Area) => maps.some(({ id }) => (OUTPOSTS.get(id)?.kind ?? "mission") === "mission");
    const byName = map.areas.filter(isLand).sort((a, b) => areaName(a).localeCompare(areaName(b)));
    put(
      times(byName.length, "map"),
      ...list("Maps", byName.map((at) => ({ kind: "area", at }))),
      ...list("Towns and outposts", outposts),
      ...list("Bosses with an elite skill", map.bosses.map((at) => ({ kind: "boss", at }))),
    );
    return;
  }
  const leads = map.neighbours.length > 0 && map.exits.some((exit) => !exit.to && !exit.beyond)
    ? `Not every exit is known. By the wiki, this map borders on ${sentence(map.neighbours)}.`
    : undefined;
  const tamed = map.tameable.length > 0 ? `By the wiki, these can be tamed here: ${sentence(map.tameable)}.` : undefined;
  const kinds = foeKinds(map.groups);
  const foes = kinds.reduce((sum, { foes }) => sum + foes.length, 0);
  put(
    foes > 0 ? times(foes, "foe") : "",
    ...hottest(map),
    ...list("Exits", map.exits.map((at) => ({ kind: "exit", at })), leads),
    ...(kinds.length > 0 ? [part("Foes", 0, foeTable(kinds))] : []),
    ...list("Towns and outposts on this ground", outposts),
    ...list("Doors", map.doors.map((at) => ({ kind: "door", at })), "Each was closed when somebody recorded it. It can be open at another time."),
    ...list("Resurrection shrines", map.shrines.map((at) => ({ kind: "shrine", at })), "After a wipe, the party comes back at the nearest one it has been close to."),
    ...(map.groups.length === 0 && map.pieces.size > 0 ? [part("Foes", 0, element("p", "No foes are stored for this map."))] : []),
    ...list("Groups of foes", map.groups.map((at) => ({ kind: "group", at }))),
    ...list("Bosses with an elite skill", map.bosses.map((at) => ({ kind: "boss", at }))),
    ...(map.animals.length === 0 && map.tameable.length > 0 ? [part("Animals", 0, element("p", `${tamed} Nobody has recorded where they stand.`))] : []),
    ...list("Animals", map.animals.map((at) => ({ kind: "animal", at })), tamed),
    ...list("NPCs", map.npcs.map((at) => ({ kind: "npc", at }))),
    ...list("Notes", map.notes.map((at) => ({ kind: "note", at }))),
  );
}

/** The hottest places of the heatmap that is shown. */
function hottest(map: GameMap): HTMLElement[] {
  const peaks = heatmaps.peaks();
  if (!peaks) return [];
  const items = element("ul");
  for (const at of peaks.places) {
    const button = element("button") as HTMLButtonElement;
    button.type = "button";
    button.append(element("span", whereIs(map, at)), element("small", at.words));
    button.addEventListener("click", () => {
      view.goTo(at);
      choose({ kind: "point", at: { x: Math.round(at.x), y: Math.round(at.y) } });
    });
    const item = element("li");
    item.append(button);
    items.append(item);
  }
  const all = element("details") as HTMLDetailsElement;
  all.open = true;
  all.append(element("summary", TITLES[peaks.what]), element("p", "For one run on average."), items);
  return [all];
}

/** The group of foes, the exit or the shrine that is the nearest to a place. */
function whereIs(map: GameMap, at: Point): string {
  const isHard = readNow().mode === "hard";
  const nearest = <T extends Point>(all: T[], name: (it: T) => string) => {
    const far = (it: T) => Math.hypot(it.x - at.x, it.y - at.y);
    const [near] = all.filter((it) => far(it) < NEAR).sort((a, b) => far(a) - far(b));
    return near && { name: name(near), far: far(near) };
  };
  const all = [
    nearest(map.groups.filter(({ hard }) => hard === isHard), groupName),
    nearest(map.exits, (it) => `Near ${exitName(it)}`),
    nearest(map.shrines, () => "Near a resurrection shrine"),
  ];
  return all.filter((it) => it !== undefined).sort((a, b) => a.far - b.far)[0]?.name ?? written(at);
}

/** What is further away than this from a hot place has little to do with it. */
const NEAR = 2_000;

/** The other pages about this map. The website knows them, and a page that only has a file does not. */
async function listMore(of: GameMap) {
  const slug = known.find(({ id, foes }) => id === of.id && foes.normal + foes.hard > 0)?.slug;
  const pane = get("more");
  pane.hidden = true;
  if (!slug || of.pieces.size === 0) return;
  const [overview, all] = await Promise.all([loadOverview(), loadMeasured(slug)]).catch(() => [null, null] as const);
  if (map !== of) return;
  const links = moreAbout(slug, overview?.maps[slug] ?? null, all).map(({ title, about, link }) => {
    const leads = element("a") as HTMLAnchorElement;
    leads.href = link;
    leads.append(element("b", title), element("small", about));
    return leads;
  });
  pane.replaceChildren(element("h2", "More about this map", "head"), ...links);
  pane.hidden = false;
}

/** Longer lists than this are closed at first. */
const LONG = 40;

/** A click goes to one of the kind, and the next click to the next one. */
function foeTable(kinds: FoeKind[]): HTMLElement {
  const items = element("ul", "", "foes");
  for (const { name, levels, isBoss, foes } of kinds) {
    const button = element("button", "", isBoss ? "is-boss" : "") as HTMLButtonElement;
    button.type = "button";
    button.title = foes.length > 1 ? "Shows one after the other" : "";
    button.append(element("span", name), element("small", levels), element("b", String(foes.length)));
    let next = 0;
    button.addEventListener("click", () => {
      const at = foes[next++ % foes.length]!;
      view.goTo(at);
      choose({ kind: "foe", at });
    });
    const item = element("li");
    item.append(button);
    items.append(item);
  }
  return items;
}

/** What a list says beside the name. */
function shortOf(place: Place): string {
  switch (place.kind) {
    case "group": return times(place.at.foes.length, "foe");
    case "npc": return place.at.kind === "others" ? "" : lookOf(place.at.kind).name;
    case "outpost": return OUTPOST_KINDS[place.at.kind].one;
    case "boss": return place.at.elite ?? "";
    case "animal": return `level ${place.at.level}`;
    default: return "";
  }
}

const sentence = (names: string[]) => new Intl.ListFormat("en").format(names);

// One place

function titleOf(place: Place): string {
  switch (place.kind) {
    case "exit": return exitName(place.at);
    case "outpost": return place.at.name;
    case "door": return map && map.doors.length > 1 ? `Door ${map.doors.indexOf(place.at) + 1}` : "Door";
    case "shrine": return "Resurrection shrine";
    case "npc": return place.at.name ?? `Unnamed (model ${place.at.model})`;
    case "animal":
      return place.at.name ?? `Unnamed animal (model ${place.at.model})`;
    case "foe": return place.at.name;
    case "group": return groupName(place.at);
    case "boss": return place.at.name;
    case "area": return areaName(place.at);
    case "note": return place.at.what[0]!.toUpperCase() + place.at.what.slice(1);
    case "point": return "Point on the map";
  }
}

const mode = (group: Group) => (group.hard ? "hard mode" : "normal mode");
const inMission = ({ mission }: Group): [string, string][] => (mission === null ? [] : [["Mission", mission]]);
const times = (count: number, what: string) => `${count} ${what}${count === 1 ? "" : "s"}`;

function factsOf(place: Place): [string, string][] {
  switch (place.kind) {
    case "exit": {
      const { to } = place.at;
      return to ? [["Leads to", to.outpost ? `${to.name}, ${OUTPOST_KINDS[to.outpost.kind].one.toLowerCase()}` : to.name]] : [];
    }
    case "outpost": {
      const o = place.at;
      const who = (world?.npcKindsAt(o) ?? []).map((kind) => lookOf(kind).name);
      return [
        ["Kind", OUTPOST_KINDS[o.kind].one],
        ["Region", `${o.region}${o.campaign === "Core" ? "" : `, ${o.campaign}`}`],
        ...(who.length > 0 ? [["NPCs", `${who.join(", ")}, by the wiki`] as [string, string]] : []),
        ...(o.isSure ? [] : [["Place", "Only about right"] as [string, string]]),
      ];
    }
    case "door": return [["Ground", `Level ${place.at.plane}, was closed`]];
    case "shrine": return [["Source", "Read from the props of the map in Gw.dat"]];
    case "npc": {
      const n = place.at;
      return [
        ["Level", `${n.level}${n.profession ? ` ${n.profession}` : ""}`],
        ["Seen", `in ${times(n.seen, "visit")}`],
        ...(n.shop
          ? [["Shop", n.shop] as [string, string]]
          : n.wiki && n.wiki.services.length > 0 ? [["Does", n.wiki.services.join(", ")] as [string, string]] : []),
        ...(n.goesAlong ? [["Moving", "Walks along with you"] as [string, string]] : []),
        ...(n.patrol.length > 1 ? [["Moving", `Patrol${n.speed === null ? "" : `, ${n.speed} per second`}`] as [string, string]] : []),
        ...(n.says ? [["Says", n.says] as [string, string]] : []),
      ];
    }
    case "animal": {
      const a = place.at;
      return [
        ["Level", String(a.level)],
        ["Tameable", a.tameable ? "Yes" : a.name ? "Not in the list of the wiki" : "Not known without its name"],
        ["Seen", `in ${a.seen} of ${times(a.visits, "visit")}`],
        ["Place", "Where it was first seen. It walks around."],
      ];
    }
    case "foe": {
      const f = place.at;
      return [
        ["Level", `${f.level}${f.profession ? ` ${f.profession}` : ""}${f.boss ? ", boss" : ""}, ${mode(f.group)}`],
        ...inMission(f.group),
        ["Group", String(f.group.number)],
        ...(f.guessed ? [["Name", "A guess from the wiki, until a recording has it"] as [string, string]] : []),
        ...(f.appeared || f.wave > 0 ? [["Spawn", late(f)] as [string, string]] : []),
        ...(f.walking ? [["Moving", "Was walking when first seen"] as [string, string]] : []),
      ];
    }
    case "group": {
      const g = place.at;
      const sizes = g.sizes.map((s) => `${s.foes} (${times(s.visits, "visit")})`);
      return [
        ...inMission(g),
        ["Mode", g.hard ? "Hard" : "Normal"],
        ["Seen", `in ${g.seen} of ${times(g.visits, "visit")}`],
        ...(sizes.length > 0 ? [["Foes", sizes.join(", ")] as [string, string]] : []),
        ...g.kinds.map((k): [string, string] => [k.name, `level ${k.level}, ${Number(k.average.toFixed(1))} on average`]),
        ["Place", `varies by about ${Math.round(g.varies)}`],
        ...ambushLayers.flatMap((layer): [string, string][] => {
          const count = g.foes.filter((f) => ambushOf(f) === layer).length;
          const how = layer === "waves" ? "come when others of the group are dead" : "only appeared when you were near";
          return count > 0 ? [[AMBUSHES[layer].name, `${count} of ${g.foes.length} ${how}`]] : [];
        }),
      ];
    }
    case "boss": {
      const b = place.at;
      return [
        ...(b.profession ? [["Profession", b.profession] as [string, string]] : []),
        ...(b.elite ? [["Elite skill", b.elite] as [string, string]] : []),
        ...(b.when.length > 0 || b.hardOnly
          ? [["Only", [...b.when, ...(b.hardOnly ? ["in hard mode"] : [])].join(", ")] as [string, string]]
          : []),
        ...(b.seldom ? [["Seldom", "Does not come each time"] as [string, string]] : []),
        ...(b.patrols ? [["Moving", "Patrols from there"] as [string, string]] : []),
        ["Source", "GWToolbox++ and gw1-database. The place is only about right."],
      ];
    }
    case "area": return [];
    case "note": {
      const n = place.at;
      return [
        ...(n.normalLevel === null ? [] : [["Level", `${n.normalLevel}${n.hardLevel === null ? "" : `, ${n.hardLevel} in hard mode`}`] as [string, string]]),
        ["Source", n.source],
      ];
    }
    case "point": {
      if (map && map.areas.length > 0) return [];
      const planes = (isBeyond: boolean) => {
        const some = [...(map?.pieces ?? [])].filter(([number]) => map?.beyond.has(number) === isBeyond);
        return planesAt(some.map(([, piece]) => piece), place.at.x, place.at.y).join(" and ");
      };
      const [near, out] = [planes(false), planes(true)];
      const parts = [...(near ? [`Walkable, level ${near}`] : []), ...(out ? [`Out of reach, level ${out}`] : [])];
      const heat = heatmaps.wordsAt(place.at.x, place.at.y);
      return [["Ground", parts.join(". ") || "Not walkable"], ...(heat ? [["Heatmap", `${capital(heat)} per run around here`] as [string, string]] : [])];
    }
  }
}

function choose(place: Place | undefined) {
  view.chosen = place;
  view.redraw();
  details.hidden = !place;
  if (!place) {
    if (document.body.dataset.sheet === "details") openSheet("none");
    return;
  }
  openSheet("details");
  const facts = element("dl");
  for (const [name, value] of factsOf(place)) facts.append(element("dt", name), element("dd", value));
  // A bot counts from the middle of each map
  const area = place.kind === "area" ? place.at : areaOfPlace(place);
  const position = written(area ? inMap(area, place.at) : place.at);
  const copy = element("button", `Copy ${position}`, "button") as HTMLButtonElement;
  copy.type = "button";
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(position);
      copy.textContent = `Copied ${position}`;
    } catch {
      copy.textContent = `Could not copy ${position}`;
    }
  });
  const wares = place.kind === "npc" ? [
    ...waresOf(place.at).map(listOf),
    ...(place.at.wiki ? [...questList(questsOf(place.at.wiki.quests)), pageOf(place.at.wiki.source)] : []),
  ] : [];
  const title = place.kind === "point" && area ? areaName(area) : titleOf(place);
  const isOutside = place.kind === "area" || (!area && (map?.areas.length ?? 0) > 0);
  const behind = place.kind === "outpost" ? place.at.map : place.kind === "exit" ? place.at.to?.id : undefined;
  const page = place.kind === "outpost" ? [pageOf(`https://wiki.guildwars.com/wiki/${encodeURIComponent(place.at.page.replaceAll(" ", "_"))}`)] : [];
  const buttons = behind !== undefined ? maps.filter(({ id }) => id === behind).map(opener) : area ? opens(area) : [];
  const head = element("h2", "", "head");
  const close = element("button", "×") as HTMLButtonElement;
  close.type = "button";
  close.setAttribute("aria-label", "Close");
  close.addEventListener("click", () => choose(undefined));
  const about = shortOf(place);
  head.append(element("span", title), ...(about ? [element("small", about)] : []), close);
  const body = element("div", "", "body");
  body.append(facts, ...(isOutside ? [] : [copy]), ...wares, ...buttons, ...page);
  details.replaceChildren(head, body);
}

/** On a small screen only one of the panes is open, below the map. On a large one all of them are. */
function openSheet(which: "none" | "layers" | "places" | "story" | "details") {
  document.body.dataset.sheet = which;
  for (const button of get("tabs").querySelectorAll<HTMLElement>("button")) {
    button.setAttribute("aria-pressed", String(button.dataset.sheet === which));
  }
}
get("tabs").addEventListener("click", (event) => {
  const which = (event.target as HTMLElement).dataset.sheet as Parameters<typeof openSheet>[0] | undefined;
  if (!which) return;
  // A second click closes it
  const next = document.body.dataset.sheet === which ? "none" : which;
  openStory(next === "story");
  openSheet(next);
});
openSheet("none");

/** More rows than this are only shown after a click. */
const SHORT = 4;

function listOf({ title, rows, note }: List): HTMLElement {
  const list = element("details") as HTMLDetailsElement;
  list.open = rows.length <= SHORT;
  const table = element("table");
  for (const { name, price, more = [] } of rows) {
    const what = element("td", name);
    what.append(...more.map((line) => element("small", line)));
    const row = element("tr");
    if (price) row.append(what, element("td", price));
    else {
      (what as HTMLTableCellElement).colSpan = 2;
      row.append(what);
    }
    table.append(row);
  }
  list.append(element("summary", rows.length > 1 ? `${title} (${rows.length})` : title), table, ...(note ? [element("p", note)] : []));
  return list;
}

/** Each quest opens with a click of its own. */
function questList(quests: Told[]): HTMLElement[] {
  if (quests.length === 0) return [];
  const list = element("details") as HTMLDetailsElement;
  list.open = quests.length <= SHORT;
  list.append(element("summary", quests.length > 1 ? `Quests (${quests.length})` : "Quest"), ...quests.map((quest) => questRow(quest)));
  return [list];
}

/** `more` comes after what the wiki says about it. */
function questRow(quest: Told, more: HTMLElement[] = []): HTMLElement {
  const parts = [element("span", quest.name), ...(quest.short ? [element("small", quest.short)] : [])];
  if (quest.facts.length === 0 && more.length === 0) {
    const line = element("div", "", "quest");
    line.append(...parts);
    return line;
  }
  const one = element("details", "", "quest");
  const summary = element("summary");
  summary.append(...parts);
  const facts = element("dl");
  for (const { title, rows } of quest.facts) {
    const all = element("dd");
    all.append(...rows.map((row) => element("div", row)));
    facts.append(element("dt", title), all);
  }
  // Whatever the wiki has a page for, we have one for too
  one.append(summary, facts, ...more, ...(quest.source ? [linkOf(linkTo("quests", slugOf(quest.name)), "Everything about it"), pageOf(quest.source)] : []));
  return one;
}

// The main quests

const story = { campaign: CAMPAIGNS[0]!, profession: CLASSES[0]!, began: true };

const upper = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

/** Takes the place of what is on the map while it is open. */
function openStory(isOpen: boolean) {
  get("story").hidden = !isOpen;
  get("places").hidden = isOpen;
  const button = get("story-open");
  button.setAttribute("aria-expanded", String(isOpen));
  button.textContent = isOpen ? "Back to the map" : "Main quests";
  if (!isOpen) return;
  choose(undefined);
  tellStory();
}

function tellStory() {
  const pick = (label: string, options: string[], now: string, change: (value: string) => void) => {
    const select = document.createElement("select");
    select.append(...options.map((option) => new Option(upper(option), option, false, option === now)));
    select.addEventListener("change", () => {
      change(select.value);
      tellStory();
    });
    const all = element("label", label);
    all.append(select);
    return all;
  };
  const { campaign, profession } = story;
  const isBeginner = canBegin(campaign, profession);
  const began = isBeginner && story.began;
  const chapters = wayOf(world?.mainQuests() ?? [], campaign, profession, began);
  const count = chapters.reduce((sum, { quests }) => sum + quests.length, 0);
  let number = 0;
  const body = element("div", "", "body");
  body.append(
    pick("Class", CLASSES, profession, (value) => { story.profession = value; }),
    pick("Campaign", CAMPAIGNS, campaign, (value) => { story.campaign = value; }),
    ...(isBeginner ? [pick("Began in", ["this campaign", "another campaign"], began ? "this campaign" : "another campaign", (value) => { story.began = value === "this campaign"; })] : []),
    element("p", `${count} main quests and missions, in their order.${isBeginner || campaign === "Eye of the North" ? "" : ` A ${profession} comes here from another campaign.`}`),
    ...chapters.flatMap(({ chapter, quests }) => [
      element("h2", chapter),
      ...quests.map(({ quest, onlyIf, givers }) => {
        const [told] = questsOf([quest]);
        // That they are main quests is clear here
        const kind = quest.kind === "Mission" ? "Mission" : "";
        const short = [kind, onlyIf].filter(Boolean).join(", ");
        const who = givers.map(({ name, map, npc }) => {
          if (map === null || npc === null) return element("p", `From ${name}`);
          const button = element("button", `Show ${name}`, "button") as HTMLButtonElement;
          button.type = "button";
          button.addEventListener("click", () => void showNpc(map, npc));
          return button;
        });
        return questRow({ ...told!, name: `${++number}. ${quest.name}`, short }, who);
      }),
    ]),
  );
  get("story").replaceChildren(element("h2", "Main quests", "head"), body);
}

/** Opens the map where the NPC was recorded. The list stays open. */
async function showNpc(id: number, npc: number) {
  await show(String(id));
  const at = map?.id === id ? map.npcs.find((one) => one.id === npc) : undefined;
  if (!at) return;
  view.goTo(at);
  choose({ kind: "npc", at });
}

get("story-open").addEventListener("click", () => {
  const isOpen = get("story").hidden !== false;
  openStory(isOpen);
  openSheet(isOpen ? "story" : "none");
});

function pageOf(source: string): HTMLElement {
  const line = linkOf(source, "Its page in the wiki");
  const link = line.firstElementChild as HTMLAnchorElement;
  link.target = "_blank";
  link.rel = "noreferrer";
  return line;
}

function linkOf(address: string, words: string): HTMLElement {
  const link = element("a", words) as HTMLAnchorElement;
  link.href = address;
  const line = element("p");
  line.append(link);
  return line;
}

/** On a continent, the map that a place belongs to. */
function areaOfPlace(place: Place): Area | undefined {
  const areas = map?.areas ?? [];
  // Maps overlap on a continent
  if (place.kind === "outpost") return areas.find(({ maps }) => maps.some(({ id }) => id === place.at.map));
  return areas.length > 0 ? areaAt(areas, place.at) : undefined;
}

/** A button for each map with this ground. */
function opens(area: Area): HTMLElement[] {
  const here = maps.filter(({ id }) => area.maps.some((one) => one.id === id));
  return [element("h3", here.length > 1 ? "Maps with this ground" : "Map"), ...here.map(opener)];
}

function opener(entry: MapEntry): HTMLElement {
  const button = element("button", `Open ${titleOfMap(entry)}`, "button open-map") as HTMLButtonElement;
  button.type = "button";
  button.addEventListener("click", () => void show(String(entry.id)));
  return button;
}

/** As the JSON bots write a point. */
const written = (at: Point) => `[${Math.round(at.x)}, ${Math.round(at.y)}]`;

// Mouse, touch and keys

const fingers = new Map<number, { x: number; y: number }>();
let moved = 0;
/** The right button turns the map, and so does the left one with Shift. */
let turns = false;

const onCanvas = (event: MouseEvent) => {
  const box = canvas.getBoundingClientRect();
  return { x: event.clientX - box.left, y: event.clientY - box.top };
};

canvas.addEventListener("pointerdown", (event) => {
  canvas.setPointerCapture(event.pointerId);
  if (fingers.size === 0) {
    moved = 0;
    turns = event.button === 2 || event.shiftKey;
  }
  fingers.set(event.pointerId, onCanvas(event));
  tip.hidden = true;
});

canvas.addEventListener("pointermove", (event) => {
  const now = onCanvas(event);
  const before = fingers.get(event.pointerId);
  if (!before) return point(now);
  const other = [...fingers].find(([id]) => id !== event.pointerId)?.[1];
  moved += Math.hypot(now.x - before.x, now.y - before.y);
  if (other) {
    const apart = (p: { x: number; y: number }) => Math.max(1, Math.hypot(p.x - other.x, p.y - other.y));
    view.move((now.x - before.x) / 2, (now.y - before.y) / 2);
    view.zoomBy(apart(now) / apart(before), (now.x + other.x) / 2, (now.y + other.y) / 2);
    const angle = (p: { x: number; y: number }) => Math.atan2(p.y - other.y, p.x - other.x);
    const turned = angle(now) - angle(before);
    if (view.isDeep) view.turn(-Math.atan2(Math.sin(turned), Math.cos(turned)), 0);
  } else if (turns && view.isDeep) {
    view.turn((now.x - before.x) * 0.006, (now.y - before.y) * 0.005);
  } else {
    view.move(now.x - before.x, now.y - before.y);
  }
  fingers.set(event.pointerId, now);
});

canvas.addEventListener("pointerup", (event) => {
  const at = onCanvas(event);
  // A hand is never quite still
  if (fingers.delete(event.pointerId) && fingers.size === 0 && moved < 5 && map && !turns) {
    choose(view.placeAt(at.x, at.y) ?? { kind: "point", at: view.toMap(at.x, at.y) });
  }
});
canvas.addEventListener("contextmenu", (event) => {
  if (view.isDeep) event.preventDefault();
});
canvas.addEventListener("pointercancel", (event) => fingers.delete(event.pointerId));
canvas.addEventListener("pointerleave", () => {
  tip.hidden = true;
  get("cursor").textContent = "";
});

function point(at: { x: number; y: number }) {
  if (!map) return;
  const here = view.toMap(at.x, at.y);
  const area = map.areas.find((area) => isIn(area, here));
  const heat = heatmaps.wordsAt(here.x, here.y);
  get("cursor").textContent = map.areas.length === 0 ? `${heat ? `${capital(heat)} per run around here  ` : ""}${written(here)}` : area ? areaName(area) : "";
  const place = view.placeAt(at.x, at.y);
  canvas.style.cursor = place ? "pointer" : "";
  tip.hidden = !place;
  if (!place) return;
  const level = place.kind === "foe" || place.kind === "npc" || place.kind === "animal" ? `, level ${place.at.level}` : "";
  tip.textContent = titleOf(place) + level;
  const left = Math.min(at.x + 14, canvas.clientWidth - tip.offsetWidth - 8);
  tip.style.transform = `translate(${left}px, ${Math.max(8, at.y - 38)}px)`;
}

canvas.addEventListener("wheel", (event) => {
  event.preventDefault();
  const { x, y } = onCanvas(event);
  // Some mice count in lines and not in pixels
  const pixels = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? event.deltaY : event.deltaY * 33;
  view.zoomBy(Math.exp(-Math.max(-300, Math.min(300, pixels)) * 0.002), x, y);
}, { passive: false });

const KEYS: Record<string, () => void> = {
  ArrowLeft: () => view.move(80, 0),
  ArrowRight: () => view.move(-80, 0),
  ArrowUp: () => view.move(0, 80),
  ArrowDown: () => view.move(0, -80),
  "+": () => view.zoomBy(1.4),
  "=": () => view.zoomBy(1.4),
  "-": () => view.zoomBy(1 / 1.4),
  "0": () => view.fit(),
  q: () => view.turn(-0.2, 0),
  e: () => view.turn(0.2, 0),
  r: () => view.turn(0, 0.1),
  f: () => view.turn(0, -0.1),
  "3": () => {
    if (!get("deep").hidden) get("deep").click();
  },
  Escape: () => choose(undefined),
};
canvas.addEventListener("keydown", (event) => {
  const act = event.ctrlKey || event.metaKey || event.altKey ? undefined : KEYS[event.key];
  if (!act) return;
  event.preventDefault();
  act();
});

get("zoom").addEventListener("click", (event) => {
  const which = (event.target as Element).closest<HTMLElement>("[data-zoom]")?.dataset.zoom;
  if (which === "in") view.zoomBy(1.6);
  if (which === "out") view.zoomBy(1 / 1.6);
  if (which === "all") view.fit();
  if (which === "walk" && map && map.id !== null) {
    const { id } = map;
    void import("../walk/open").then(({ openWalk }) => openWalk({ map: id, ...view.looksAt }));
  }
  if (which === "deep") {
    try {
      view.setDeep(!view.isDeep);
    } catch (error) {
      get("about").textContent = error instanceof Error ? error.message : String(error);
    }
    listViews();
  }
});

// Those that work wherever the focus is, except while one types
window.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === "f") {
    event.preventDefault();
    get("map").focus();
    return;
  }
  if (event.key === "Escape" && !get("loading").hidden) stop.abort();
  const isTyping = event.target instanceof HTMLInputElement && event.target.type === "text";
  if (isTyping || event.target === canvas || event.ctrlKey || event.metaKey || event.altKey) return;
  if (["+", "=", "-", "0", "3", "Escape"].includes(event.key)) KEYS[event.key]!();
});

window.addEventListener("hashchange", () => {
  const key = location.hash ? wanted() : undefined;
  if (key !== undefined) void show(key);
});

putBar(get("site"), {
  at: "map-viewer",
  choose(chosen, mode) {
    if (mode !== lastMode) {
      lastMode = mode;
      for (const layer of foeLayers) view.setShown(layer, FOES[layer].mode === mode);
      keepSettings();
      if (map) listLayers(map);
      heatmaps.setMode(mode);
    }
    if (chosen && String(chosen.id) !== current) void show(String(chosen.id));
  },
});

for (const field of document.querySelectorAll<HTMLInputElement>("input.file")) {
  field.addEventListener("change", () => openAll(field.files));
}
function openAll(chosen: FileList | null | undefined) {
  if (chosen && chosen.length > 0) void open(() => Promise.all([...chosen].map(async (file) => new Uint8Array(await file.arrayBuffer()))));
}
window.addEventListener("dragover", (event) => event.preventDefault());
window.addEventListener("drop", (event) => {
  event.preventDefault();
  openAll(event.dataTransfer?.files);
});

for (const [name, color] of Object.entries(COLORS)) document.documentElement.style.setProperty(`--${name}`, color);
void document.fonts.ready.then(() => view.redraw());

/** Escape stops the download. */
const stop = new AbortController();
loading.begin(settings.title);
// It began when the address was opened
loading.finish("page");
void open(async () => {
  const fetchFile = async (step: "world" | "ground") => {
    await loading.start(step);
    const file = await download(`/${step}.db`, (progress) => loading.tell(step, progress), stop.signal);
    loading.finish(step, file !== null);
    return file;
  };
  const [places, ground] = await Promise.all([fetchFile("world"), fetchFile("ground")]).catch((error: unknown) => {
    throw stop.signal.aborted ? new Error("Loading was stopped. Reload the page to try again.") : error;
  });
  if (!places) throw new Error("There is no world/world.db in the repository.");
  // The ground of the maps that were not recorded. The others can be shown without it
  return ground ? [ground, places] : [places];
});
