import { createFileRoute } from "@tanstack/react-router";
import { askRoute, type AnyRoute } from "../community/calls";
import { Community } from "../community/page";
import { ROUTE_KINDS } from "../community/routes";
import { aboutShared, headOf } from "../shared/head";

export const Route = createFileRoute("/routes/{-$id}")({
  // The server loads one of them with the page, so that a link in a chat shows what it leads to
  loader: async ({ params: { id } }) => (id ? await askRoute({ data: { id } }) : null),
  head: ({ loaderData }) => {
    const one = loaderData ? (JSON.parse(loaderData) as AnyRoute | null) : null;
    if (!one) return { meta: [{ title: "Routes - Rust4GW" }] };
    if ("shared" in one) return headOf(one.shared.name, aboutShared(one.shared));
    const { name, kind, about } = one.ours.route;
    return headOf(name, `${ROUTE_KINDS[kind].one} by Rust4GW. ${about}`.trim());
  },
  component: Page,
});

function Page() {
  const data = Route.useLoaderData();
  return <Community one={data === null ? undefined : (JSON.parse(data) as AnyRoute | null)} />;
}
