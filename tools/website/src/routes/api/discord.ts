import { createFileRoute } from "@tanstack/react-router";
import { answerHere } from "../../../server/discord/here";

export const Route = createFileRoute("/api/discord")({ server: { handlers: { POST: ({ request }) => answerHere(request) } } });
