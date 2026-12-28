import { createFileRoute } from "@tanstack/react-router";
import { askOne } from "../shared/calls";
import { Shared } from "../shared/page";
import type { SharedOne } from "../shared/shared";
import { count } from "../site/words";

export const Route = createFileRoute("/shared/{-$id}")({
  // The server loads one of them with the page, so that a link in a chat shows what it leads to
  loader: async ({ params: { id } }) => (id ? await askOne({ data: { id } }) : null),
  head: ({ loaderData }) => {
    const one = loaderData ? (JSON.parse(loaderData) as SharedOne | null) : null;
    if (!one) return { meta: [{ title: "Shared teams and routes - Rust4GW" }] };
    const about = `${one.kind === "team" ? "A team" : "A farm route"} by ${one.by}, ${one.mode} mode${one.stars === null ? "" : `, ${one.stars.toFixed(1)} of 5 stars from ${count(one.ratings, "person", "people")}`}. ${one.note}`.trim();
    return {
      meta: [
        { title: `${one.name} - Rust4GW` },
        { name: "description", content: about },
        { property: "og:title", content: one.name },
        { property: "og:description", content: about.slice(0, 300) },
        { property: "og:site_name", content: "Rust4GW" },
        { property: "og:type", content: "website" },
      ],
    };
  },
  component: Page,
});

function Page() {
  const data = Route.useLoaderData();
  return <Shared one={data === null ? undefined : (JSON.parse(data) as SharedOne | null)} />;
}
