import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../server/answers";

export const Route = createFileRoute("/simulate")({ server: { handlers: { POST: ({ request }) => answers().simulate(request) } } });
