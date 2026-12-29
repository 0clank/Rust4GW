import { createFileRoute, redirect } from "@tanstack/react-router";
import { askOne } from "../shared/calls";
import { aboutShared, headOf } from "../shared/head";
import { Shared } from "../shared/page";
import type { SharedOne } from "../shared/shared";

export const Route = createFileRoute("/shared/{-$id}")({
  // The server loads one of them with the page, so that a link in a chat shows what it leads to
  loader: async ({ params: { id }, location }) => {
    // Routes were in this list too, and some have a link to it
    if (!id && new URLSearchParams(location.searchStr).get("kind") === "way") throw redirect({ href: "/routes?by=players" });
    return id ? await askOne({ data: { id } }) : null;
  },
  head: ({ loaderData }) => {
    const one = loaderData ? (JSON.parse(loaderData) as SharedOne | null) : null;
    return one ? headOf(one.name, aboutShared(one)) : { meta: [{ title: "Shared teams - Rust4GW" }] };
  },
  component: Page,
});

function Page() {
  const data = Route.useLoaderData();
  return <Shared one={data === null ? undefined : (JSON.parse(data) as SharedOne | null)} />;
}
