import { createFileRoute } from "@tanstack/react-router";
import { getStage } from "../../../../server/films-here";

export const Route = createFileRoute("/api/films/stage/$map")({ server: { handlers: { GET: ({ request, params }) => getStage(request, params.map) } } });
