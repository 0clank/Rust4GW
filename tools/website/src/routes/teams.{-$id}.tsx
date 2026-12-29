import { createFileRoute } from "@tanstack/react-router";
import { askOne } from "../shared/calls";
import { aboutShared, headOf } from "../shared/head";
import { Shared } from "../shared/page";
import type { SharedOne } from "../shared/shared";

export const Route = createFileRoute("/teams/{-$id}")({
  // The server loads one of them with the page, so that a link in a chat shows what it leads to
  loader: async ({ params: { id } }) => (id ? await askOne({ data: { id } }) : null),
  head: ({ loaderData }) => {
    const one = loaderData ? (JSON.parse(loaderData) as SharedOne | null) : null;
    return one ? headOf(one.name, aboutShared(one)) : { meta: [{ title: "Teams - Rust4GW" }] };
  },
  component: Page,
});

function Page() {
  const data = Route.useLoaderData();
  return <Shared one={data === null ? undefined : (JSON.parse(data) as SharedOne | null)} />;
}
