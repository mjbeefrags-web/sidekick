import { Cloud, FlaskConical, Monitor, Network } from "lucide-react";
import type { Destination, Target } from "../lib/types";

export const places: Record<Destination, { name: string; icon: typeof Monitor }> = {
  local: { name: "on this PC", icon: Monitor },
  network: { name: "on another computer", icon: Network },
  cloud: { name: "in the cloud", icon: Cloud },
};

/** The sentence that says where the next message goes. */
export function whereTo(target: Target | null): string {
  if (!target) return "Checking the model";
  if (!target.ready || !target.model) return target.provider === "none" ? "No model chosen yet" : `${target.providerName} isn't ready`;
  if (target.provider === "demo") return "Demo mode. Replies are scripted, not AI";
  if (target.provider === "anthropic") return `Goes to ${target.model.label} at Anthropic, in the cloud`;
  return `Goes to ${target.model.label} ${places[target.model.destination].name}`;
}

export function DestinationIcon({ target }: { target: Target | null }) {
  const Icon = target?.provider === "demo" ? FlaskConical : target?.model ? places[target.model.destination].icon : Monitor;
  return <Icon aria-hidden className={target?.ready ? "size-4 shrink-0 text-accent" : "size-4 shrink-0 text-muted"} />;
}
