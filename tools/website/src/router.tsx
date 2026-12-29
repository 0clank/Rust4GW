import { createRouter } from "@tanstack/react-router";
import { routeTree } from "./routeTree.gen";
import { Opening } from "./site/loading";

export function getRouter() {
  return createRouter({
    routeTree,
    // The server sends this in place of a page that is drawn in the browser. It goes as soon as the page is there
    defaultPendingComponent: Opening,
    defaultPendingMinMs: 0,
    // The pages read and write what is behind the `?` by themselves: site/address.ts. So the router leaves it as it is
    parseSearch: (text) => ({ text }),
    stringifySearch: ({ text }) => (typeof text === "string" ? text : ""),
  });
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof getRouter>;
  }
}
