import { createFileRoute } from "@tanstack/react-router";
import { askOne } from "../shared/calls";
import { headOfShared } from "../shared/head";
import { Shared } from "../shared/page";
import type { SharedOne } from "../shared/shared";

export const Route = createFileRoute("/teams/{-$id}")({
  // The server loads one of them with the page, so that a link in a chat shows what it leads to
  loader: async ({ params: { id } }) => (id ? await askOne({ data: { id } }) : null),
  head: ({ loaderData }) => headOfShared(loaderData, "Teams"),
  component: Page,
});

function Page() {
  const data = Route.useLoaderData();
  return <Shared kind="team" one={data === null ? undefined : (JSON.parse(data) as SharedOne | null)} />;
}
