import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../server/answers";

export const Route = createFileRoute("/world.db")({ server: { handlers: { GET: ({ request }) => answers().database("world", request) } } });
