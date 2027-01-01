import { createFileRoute } from "@tanstack/react-router";
import { answerFrozen } from "../../server/answers";

/** The simulation that a contest is played with: server/frozen.ts. Such as `/frozen/2027-01/world.db`. */
export const Route = createFileRoute("/frozen/$name/$")({
  server: { handlers: { GET: ({ params, request }) => answerFrozen(params.name, params._splat ?? "", request) } },
});
