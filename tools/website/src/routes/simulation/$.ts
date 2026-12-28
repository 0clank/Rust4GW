import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../../server/answers";

export const Route = createFileRoute("/simulation/$")({
  server: { handlers: { GET: ({ params, request }) => answers().simulation(params._splat ?? "", request) } },
});
