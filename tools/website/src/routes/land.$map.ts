import { createFileRoute } from "@tanstack/react-router";
import { answers } from "../../server/answers";

/** The land of a map in 3D: server/stage.ts. */
export const Route = createFileRoute("/land/$map")({ server: { handlers: { GET: ({ params, request }) => answers().stage(params.map, request) } } });
