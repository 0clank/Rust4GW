import { createFileRoute, redirect } from "@tanstack/react-router";

// The name of the page on its first day, for links that somebody has kept
export const Route = createFileRoute("/nick-sets")({
  beforeLoad: ({ location }) => {
    throw redirect({ href: `/nicholas-the-traveler${location.searchStr}` });
  },
});
