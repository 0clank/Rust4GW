import { createFileRoute } from "@tanstack/react-router";
import { answerApi } from "../../../../server/api/api";
import { here } from "../../../../server/api/here";
import { visitor } from "../../../../server/visitor";

const answer = ({ request, params }: { request: Request; params: { _splat?: string } }) => answerApi(request, `/${params._splat ?? ""}`, here(visitor()));

export const Route = createFileRoute("/api/v1/$")({ server: { handlers: { ANY: answer } } });
