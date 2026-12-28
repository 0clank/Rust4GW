import { createRootRoute, HeadContent, Outlet, Scripts } from "@tanstack/react-router";
import { useEffect, type ReactNode } from "react";
import { askMe } from "../account/calls";
import { meIs } from "../account/me";
import { hearRuns } from "../leaderboard/heard";
import icon from "../site/icon.svg?url";
import { Missing } from "../site/missing";

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1, viewport-fit=cover" },
      { name: "theme-color", content: "#1d1926" },
      { title: "Rust4GW" },
    ],
    links: [{ rel: "icon", href: icon }],
  }),
  // Each page says who is signed in, so nobody else may get the same one
  headers: () => ({ "cache-control": "private, no-cache" }),
  loader: () => askMe(),
  staleTime: Number.POSITIVE_INFINITY,
  shellComponent: Page,
  component: Inside,
  notFoundComponent: Missing,
});

function Page({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <head>
        <HeadContent />
      </head>
      <body>
        <div id="page">{children}</div>
        <Scripts />
      </body>
    </html>
  );
}

function Inside() {
  const me = Route.useLoaderData();
  // Before anything on the page is drawn that asks for it
  meIs(me);
  const { user } = me;
  useEffect(() => {
    if (user) void import("../account/sync").then((it) => it.keepInSync(user.id));
  }, [user]);
  useEffect(() => hearRuns((one) => void import("../leaderboard/send").then((it) => it.hearRun(one))), []);
  return <Outlet />;
}
