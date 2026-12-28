import { createRouter } from "@tanstack/react-router";
import { routeTree } from "./routeTree.gen";

export function getRouter() {
  return createRouter({
    routeTree,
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
