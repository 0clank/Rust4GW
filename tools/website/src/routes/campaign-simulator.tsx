import { createFileRoute } from "@tanstack/react-router";
import { CampaignSimulatorPage } from "../campaign-simulator/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/campaign-simulator")({ head: () => titled("Campaign simulator"), component: CampaignSimulatorPage });
