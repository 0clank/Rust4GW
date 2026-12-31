import { createFileRoute } from "@tanstack/react-router";
import { askCollection } from "../collections/calls";
import { Collections } from "../collections/page";
import { headOf } from "../shared/head";
import { count } from "../site/words";

export const Route = createFileRoute("/collections/{-$id}")({
  // The server loads one of them with the page, so that a link in a chat shows what it leads to. The list is `false`, and `null` is one that is gone
  loader: async ({ params: { id } }) => (id ? await askCollection({ data: { id } }) : false),
  head: ({ loaderData: one }) => (one ? headOf(one.name, `${count(one.teams.length, "team")} by ${one.by ?? "Rust4GW"}. ${one.note}`.trim()) : { meta: [{ title: "Collections - Rust4GW" }] }),
  component: Page,
});

function Page() {
  const one = Route.useLoaderData();
  return <Collections one={one === false ? undefined : one} />;
}
