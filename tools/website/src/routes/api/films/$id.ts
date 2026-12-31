import { createFileRoute } from "@tanstack/react-router";
import { getFilm } from "../../../../server/films-here";

export const Route = createFileRoute("/api/films/$id")({ server: { handlers: { GET: ({ request, params }) => getFilm(request, params.id) } } });
