import { afterEach, expect, test, vi } from "vitest";
import { askWiki, atRank, describe as describeSkill, pictureAddress, piecesOf } from "../src/site/wiki";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

// The folders are the first digits of `printf '%s' Shadow_Form.jpg | md5sum` and so on
test("a picture is where the wiki keeps it", () => {
  expect(pictureAddress("Shadow Form")).toBe("https://wiki.guildwars.com/images/e/e4/Shadow_Form.jpg");
  expect(pictureAddress('"I Am Unstoppable!"')).toMatch(/\/e\/ed\/%22I_Am_Unstoppable%21%22\.jpg$/);
});

test("a skill loses the marks of the wiki", () => {
  // The names of the fields are those of https://wiki.guildwars.com/wiki/Battle_Rage
  const page = `{{Skill infobox
| id = 1
| name = Test
| type = [[Enchantment Spell]]
| elite = y
| has-pvp = y
| energy = 5
| adrenaline =
| sacrifice = 10%
| activation = {{1/4}}
| recharge = 20
| description = [[Elite]] [[Enchantment Spell]]. For {{gr|5|17}} seconds, '''foes''' within [[earshot]] lose {{attribute|{{gr|1|3}} energy}}.{{sic}}<br/> Ends&nbsp;early.
| concise description = Short.
}}`;
  expect(describeSkill(page)).toEqual({
    kind: "Elite Enchantment Spell",
    costs: { energy: "5", sacrifice: "10", activation: "1/4", recharge: "20" },
    words: "For 5...17 seconds, foes within earshot lose 1...3 energy. Ends early.",
  });
  expect(describeSkill("{{Disambig}}")).toBe(null);
});

test("numbers of a description grow with the rank", () => {
  const [, seconds, words] = piecesOf("For 5...17 seconds.");
  expect(words).toBe(" seconds.");
  expect([0, 12, 15].map((rank) => atRank(seconds as { low: number; high: number }, rank))).toEqual([5, 15, 17]);
});

test("the wiki is asked once for all skills on the page, and is left alone for a while after it failed", async () => {
  vi.useFakeTimers();
  const asked: URL[] = [];
  let isDown = true;
  vi.stubGlobal("fetch", (address: string) => {
    asked.push(new URL(address));
    if (isDown) return Promise.reject(new Error("no network"));
    // Dash was moved to another page, and Shadow Form has none
    const query = {
      redirects: [{ from: "Dash", to: "Dash (skill)" }],
      pages: [
        { title: "Shadow Form", missing: true },
        { title: "Dash (skill)", revisions: [{ slots: { main: { content: "| type = Stance\n| description = You run." } } }] },
      ],
    };
    return Promise.resolve(Response.json({ query }));
  });
  const both = async () => {
    const said = Promise.all([askWiki("Dash"), askWiki("Shadow Form")]);
    await vi.advanceTimersByTimeAsync(1_000);
    return said;
  };
  expect(await both()).toEqual([null, null]);
  isDown = false;
  expect(await both()).toEqual([null, null]);
  expect(asked).toHaveLength(1);
  await vi.advanceTimersByTimeAsync(60_000);
  const dash = { kind: "Stance", costs: {}, words: "You run." };
  expect(await both()).toEqual([dash, null]);
  expect(await both()).toEqual([dash, null]);
  expect(asked).toHaveLength(2);
  expect(asked[1]!.searchParams.get("titles")).toBe("Dash|Shadow Form");
  // Without this the browser does not let another page read the answer
  expect(asked[1]!.searchParams.get("origin")).toBe("*");
});
