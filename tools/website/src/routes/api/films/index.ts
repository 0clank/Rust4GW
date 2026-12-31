import { createFileRoute } from "@tanstack/react-router";
import { sendFilm } from "../../../../server/films-here";

export const Route = createFileRoute("/api/films/")({ server: { handlers: { POST: ({ request }) => sendFilm(request) } } });
