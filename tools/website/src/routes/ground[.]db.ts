import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../server/answers";

export const Route = createFileRoute("/ground.db")({ server: { handlers: { GET: ({ request }) => answers().database("ground", request) } } });
