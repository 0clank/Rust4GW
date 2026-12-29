import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";

const packed = (text: string, status = 200) => new Response(text, { status, headers: { "content-length": String(text.length) } });

/** Each test begins with a page that has not loaded anything. */
let load: typeof import("../src/site/load");
let screen: typeof import("../src/site/loading");
beforeEach(async () => {
  vi.resetModules();
  load = await import("../src/site/load");
  screen = await import("../src/site/loading");
});
afterEach(() => vi.unstubAllGlobals());

const drawn = (steps: readonly ("maps" | "foes")[], failed = "") => renderToStaticMarkup(<screen.LoadingScreen of={{ what: "the farm finder", steps }} failed={failed} />);
/** The class of the row with this name. */
const stateOf = (html: string, name: string) => /class="([^"]*)"/.exec(html.split("<li").find((it) => it.includes(`>${name}<`)) ?? "")?.[1];

test("shows which files are there and how far the others are", async () => {
  // The foes stop after 3 of 10 letters
  const foes = new ReadableStream({ start: (to) => to.enqueue(new Uint8Array(3)) });
  vi.stubGlobal("fetch", async (address: string) => (address.endsWith("maps.json") ? packed('{"maps":[]}') : new Response(foes, { headers: { "content-length": "10" } })));
  const both = ["maps", "foes"] as const;
  expect(stateOf(drawn(both), "Maps")).toBe("");
  void load.load("foes");
  await load.load("maps");
  await vi.waitFor(() => expect(load.loadOf("foes")?.progress?.done).toBe(3));
  const html = drawn(both);
  expect(html).toContain("Opening the farm finder");
  expect(stateOf(html, "Maps")).toBe("is-done");
  expect(stateOf(html, "Foes")).toBe("is-now");
  expect(html).toContain("width:30%");
});

test("says which file the server did not send, and it can be asked for again", async () => {
  vi.stubGlobal("fetch", async () => packed("no", 500));
  await expect(load.load("maps")).rejects.toThrow("The server did not send maps (500).");
  const html = drawn(["maps"], "The server did not send maps (500).");
  expect(html).toContain("The farm finder could not be opened");
  expect(html).toContain("The server did not send maps (500).");
  expect(html).toContain("Try it again");
  expect(stateOf(html, "Maps")).toBe("is-missing");

  vi.stubGlobal("fetch", async () => packed('{"maps":[]}'));
  expect(await load.load("maps")).toEqual({ maps: [] });
  expect(stateOf(drawn(["maps"]), "Maps")).toBe("is-done");
});

test("two parts of a page that need the same file load it once", async () => {
  const asked = vi.fn(async () => packed('{"maps":[]}'));
  vi.stubGlobal("fetch", asked);
  await Promise.all([load.load("maps"), load.load("maps")]);
  expect(asked).toHaveBeenCalledTimes(1);
});

test("the server knows from the address what is being opened", async () => {
  const { openedAt } = await import("../src/site/needs");
  expect(openedAt("/farm-finder", "?after=gold")).toEqual({ what: "the farm finder", steps: ["maps", "foes", "items", "runs", "trips"] });
  expect(openedAt("/npcs/ezra", "").what).toBe("the NPCs");
  expect(openedAt("/map-viewer", "?map=jaya-bluffs").steps).toContain("ground");
  // The page for one question is another one
  expect(openedAt("/map-viewer", "?drops=plague-idol").steps).not.toContain("ground");
  expect(openedAt("/", "")).toEqual({ what: "the page", steps: [] });
});

test("before the scripts are there, the page itself is what it waits for", () => {
  const html = renderToStaticMarkup(<screen.LoadingScreen of={{ what: "the farm finder", steps: ["maps"] }} isFirst />);
  expect(stateOf(html, "The page")).toContain("is-now");
  expect(stateOf(html, "Maps")).toBe("");
  expect(stateOf(drawn(["maps"]), "The page")).toBe("is-done");
});
