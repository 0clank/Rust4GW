import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../server/answers";

export const Route = createFileRoute("/facts.json")({ server: { handlers: { GET: () => answers().factsFile() } } });
