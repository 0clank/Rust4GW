import { createFileRoute } from "@tanstack/react-router";

/** Tells Coolify that it runs, and nothing else. */
export const Route = createFileRoute("/health")({ server: { handlers: { GET: () => new Response("ok") } } });
