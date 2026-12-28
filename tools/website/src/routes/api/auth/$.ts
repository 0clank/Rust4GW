import { createFileRoute } from "@tanstack/react-router";
import { theAuth } from "../../../../server/auth";

const answer = async ({ request }: { request: Request }) =>
  (await theAuth())?.handler(request) ?? new Response("Nobody can sign in here at the moment.", { status: 503 });

/** Better Auth: sign in, come back from Discord, and sign out. */
export const Route = createFileRoute("/api/auth/$")({ server: { handlers: { GET: answer, POST: answer } } });
