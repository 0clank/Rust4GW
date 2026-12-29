import { createFileRoute, redirect } from "@tanstack/react-router";

/** Teams and routes were here together. Links that people have sent each other still lead to them. */
export const Route = createFileRoute("/shared/{-$id}")({
  loader: ({ params: { id }, location }) => {
    if (id) throw redirect({ href: `/teams/${encodeURIComponent(id)}` });
    const isWay = new URLSearchParams(location.searchStr).get("kind") === "way";
    throw redirect({ href: isWay ? "/routes?by=players" : `/teams${location.searchStr}` });
  },
});
