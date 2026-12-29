// What a chat shows of a link to something that somebody shares.

import { count } from "../site/words";
import type { SharedOne } from "./shared";

export const aboutShared = (one: SharedOne) =>
  `${one.kind === "team" ? "A team" : "A farm route"} by ${one.by}, ${one.mode} mode${one.stars === null ? "" : `, ${one.stars.toFixed(1)} of 5 stars from ${count(one.ratings, "person", "people")}`}. ${one.note}`.trim();

export const headOf = (name: string, about: string) => ({
  meta: [
    { title: `${name} - Rust4GW` },
    { name: "description", content: about },
    { property: "og:title", content: name },
    { property: "og:description", content: about.slice(0, 300) },
    { property: "og:site_name", content: "Rust4GW" },
    { property: "og:type", content: "website" },
  ],
});
