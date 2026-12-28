import { createRootRoute, HeadContent, Scripts } from "@tanstack/react-router";
import type { ReactNode } from "react";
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
  shellComponent: Page,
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
