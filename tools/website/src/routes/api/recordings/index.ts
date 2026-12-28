import { createFileRoute } from "@tanstack/react-router";
import { sendRecording } from "../../../../server/recordings-here";

export const Route = createFileRoute("/api/recordings/")({ server: { handlers: { POST: ({ request }) => sendRecording(request) } } });
