import { createFileRoute } from "@tanstack/react-router";

/** An address from before the website. What is behind the `#` in it goes along by itself. */
export const Route = createFileRoute("/maps")({
  server: { handlers: { GET: () => new Response(null, { status: 302, headers: { location: "/map-viewer" } }) } },
});
