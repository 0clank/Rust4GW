import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../../server/answers";

export const Route = createFileRoute("/data/$")({
  server: { handlers: { GET: ({ params, request }) => answers().data(params._splat ?? "", request) } },
});
