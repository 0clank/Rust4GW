import { createFileRoute } from "@tanstack/react-router";
import { getRecording } from "../../../../server/recordings-here";

export const Route = createFileRoute("/api/recordings/$id")({ server: { handlers: { GET: ({ request, params }) => getRecording(request, params.id) } } });
