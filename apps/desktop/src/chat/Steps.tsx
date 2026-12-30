import { Ban, Check, CircleDashed, X } from "lucide-react";
import type { ActivityEntry } from "../lib/types";

/** How a step ended, in a few words. Shared with the activity history. */
export function outcomeText(s: ActivityEntry): string {
  if (s.outcome === "stopped") return "Stopped";
  if (s.decision === "waiting") return "Waiting for you";
  if (s.decision === "denied") return "You declined";
  if (s.decision === "expired") return "Not answered in time";
  if (s.decision === "blocked") return "Not allowed";
  if (s.outcome === "running") return "Working";
  if (s.outcome === "done") return "Done";
  return "Didn't work";
}

function StepIcon({ step }: { step: ActivityEntry }) {
  const c = "mt-0.5 size-3.5 shrink-0";
  if (step.outcome === "done") return <Check aria-hidden className={c} />;
  if (step.decision === "blocked" || step.decision === "denied") return <Ban aria-hidden className={c} />;
  if (step.finishedAt) return <X aria-hidden className={c} />;
  return <CircleDashed aria-hidden className={`${c} animate-[working_1.4s_ease-in-out_infinite]`} />;
}

/** What Sidekick did while answering, in order. */
export function Steps({ steps }: { steps: ActivityEntry[] }) {
  if (steps.length === 0) return null;
  return (
    <ul aria-label="Tools used" className="mb-3 space-y-1.5 border-l border-line-strong pl-3 text-note text-muted">
      {steps.map((s) => (
        <li key={s.id} className="flex gap-2">
          <StepIcon step={s} />
          <span className="selectable min-w-0 break-words">
            <span className="text-ink">{s.title}</span>
            {s.resource && <> {s.resource}</>}. {s.outcome === "done" && s.detail ? s.detail : outcomeText(s)}
            {s.detail && (s.decision === "blocked" || s.outcome === "failed") && <>: {s.detail}</>}
          </span>
        </li>
      ))}
    </ul>
  );
}
