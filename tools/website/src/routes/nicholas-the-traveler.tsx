import { createFileRoute } from "@tanstack/react-router";
import { NickPage } from "../nick/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/nicholas-the-traveler")({ head: () => titled("Nicholas the Traveler"), component: NickPage });
