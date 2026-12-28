import { createFileRoute } from "@tanstack/react-router";
import { RecordingsPage } from "../recordings/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/recordings")({ head: () => titled("Send in recordings"), component: RecordingsPage });
