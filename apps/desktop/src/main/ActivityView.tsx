import { useCallback, useEffect, useState } from "react";
import { outcomeText } from "../chat/Steps";
import { when } from "../lib/format";
import { api } from "../lib/ipc";
import { attempt, useStore } from "../lib/store";
import type { ActivityEntry, Route } from "../lib/types";
import { Button, Confirm } from "../ui/controls";
import { Page } from "./Page";

const decisions: Record<string, string> = {
  approved: "You allowed it",
  allowed: "Allowed by your settings",
  denied: "You declined it",
  expired: "Not answered in time",
  blocked: "Blocked",
  waiting: "Waiting for you",
  you: "You did this",
};

export function ActivityView({ go }: { go: (r: Route) => void }) {
  const [items, setItems] = useState<ActivityEntry[] | null>(null);
  const [clearing, setClearing] = useState(false);
  const snapshot = useStore((s) => s.snapshot);
  const read = useCallback(() => void attempt(async () => setItems(await api.activity())), []);
  useEffect(read, [read, snapshot]);

  return (
    <Page
      title="Activity"
      intro="Every tool Sidekick used or tried to use, with who allowed it. This list stays on this PC."
      action={items && items.length > 0 && <Button onClick={() => setClearing(true)}>Clear</Button>}
    >
      {items?.length === 0 && <p className="text-muted">Nothing yet. When Sidekick reads a file, opens a page or uses any other tool, it's recorded here.</p>}
      <ul className="divide-y divide-line">
        {items?.map((a) => (
          <li key={a.id} className="grid grid-cols-[1fr_auto] gap-x-6 py-3">
            <div className="selectable min-w-0">
              <p className="font-medium">{a.title}</p>
              {a.resource && <p className="text-muted [overflow-wrap:anywhere]">{a.resource}</p>}
              <p className="mt-0.5 text-note text-muted">
                {decisions[a.decision] ?? a.decision}. {a.detail || outcomeText(a)}
              </p>
            </div>
            <div className="text-end text-note text-muted">
              <time dateTime={new Date(a.startedAt).toISOString()}>{when(a.startedAt)}</time>
              {a.conversationId && (
                <button type="button" className="mt-0.5 block w-full rounded text-end underline underline-offset-2 hover:text-ink" onClick={() => go({ view: "conversation", id: a.conversationId })}>
                  See conversation
                </button>
              )}
            </div>
          </li>
        ))}
      </ul>
      {clearing && (
        <Confirm title="Clear the activity history?" action="Clear" onClose={() => setClearing(false)} onConfirm={() => void attempt(api.clearActivity, "Activity cleared")}>
          <p>The record of what Sidekick did is removed for good. Your conversations stay.</p>
        </Confirm>
      )}
    </Page>
  );
}
