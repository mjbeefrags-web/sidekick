import { Pencil, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { CopyButton } from "../chat/Markdown";
import { when } from "../lib/format";
import { api } from "../lib/ipc";
import { attempt, useStore } from "../lib/store";
import type { Memory, Note } from "../lib/types";
import { Button, Confirm, IconButton } from "../ui/controls";
import { Page } from "./Page";

export function MemoryView() {
  const [memories, setMemories] = useState<Memory[]>([]);
  const [notes, setNotes] = useState<Note[]>([]);
  const [adding, setAdding] = useState("");
  const [deleting, setDeleting] = useState<{ what: string; run: () => Promise<void> } | null>(null);
  const snapshot = useStore((s) => s.snapshot);
  const used = snapshot?.settings.useMemory ?? true;
  const read = useCallback(() => {
    void attempt(async () => {
      const [m, n] = await Promise.all([api.memories(), api.notes()]);
      setMemories(m);
      setNotes(n);
    });
  }, []);
  useEffect(read, [read, snapshot]);

  return (
    <Page
      title="Memory and notes"
      intro={
        used
          ? "Memories are short facts sent along with your messages, to whichever model you use. Sidekick saves one only when you write it or approve it."
          : "Memory is turned off in Settings, so nothing here is sent to a model."
      }
    >
      <form
        className="mb-4 flex gap-2"
        onSubmit={async (e) => {
          e.preventDefault();
          if (adding.trim() && (await attempt(() => api.remember(adding), "Saved to memory"))) setAdding("");
        }}
      >
        <input aria-label="New memory" placeholder="Something to remember, such as: I write in British English" value={adding} onChange={(e) => setAdding(e.target.value)} className="h-9 min-w-0 flex-1 rounded-md border border-line-strong bg-raised px-2.5" />
        <Button type="submit" className="h-9" disabled={!adding.trim()}>
          Save memory
        </Button>
      </form>
      <ul className="divide-y divide-line">
        {memories.map((m) => (
          <MemoryRow key={m.id} m={m} onDelete={() => setDeleting({ what: "memory", run: () => api.deleteMemory(m.id) })} />
        ))}
      </ul>
      {memories.length === 0 && <p className="text-muted">No memories yet.</p>}

      <h2 className="mt-10 mb-1 text-body font-semibold">Notes</h2>
      <p className="mb-2 text-muted">Longer texts Sidekick wrote for you in Do mode. They're never sent to a model on their own.</p>
      <ul className="divide-y divide-line">
        {notes.map((n) => (
          <li key={n.id} className="py-3">
            <div className="flex items-center gap-1">
              <h3 dir="auto" className="selectable min-w-0 flex-1 font-medium [overflow-wrap:anywhere]">
                {n.title}
              </h3>
              <time className="mr-1 text-note text-muted">{when(n.createdAt)}</time>
              <CopyButton text={n.body} label="Copy note" />
              <IconButton label="Delete note" onClick={() => setDeleting({ what: "note", run: () => api.deleteNote(n.id) })}>
                <Trash2 />
              </IconButton>
            </div>
            <p dir="auto" className="selectable mt-1 max-h-60 overflow-y-auto whitespace-pre-wrap text-muted [overflow-wrap:anywhere]">
              {n.body}
            </p>
          </li>
        ))}
      </ul>
      {notes.length === 0 && <p className="text-muted">No notes yet. In Do mode, try: "Make a note with the main points of this."</p>}
      {deleting && (
        <Confirm title={`Delete this ${deleting.what}?`} action="Delete" onClose={() => setDeleting(null)} onConfirm={() => void attempt(deleting.run)}>
          <p>It's removed from this PC for good.</p>
        </Confirm>
      )}
    </Page>
  );
}

function MemoryRow({ m, onDelete }: { m: Memory; onDelete: () => void }) {
  const [text, setText] = useState<string | null>(null);
  if (text === null) {
    return (
      <li className="flex items-center gap-1 py-2">
        <p dir="auto" className="selectable min-w-0 flex-1 [overflow-wrap:anywhere]">
          {m.content}
        </p>
        <IconButton label="Edit memory" onClick={() => setText(m.content)}>
          <Pencil />
        </IconButton>
        <IconButton label="Delete memory" onClick={onDelete}>
          <Trash2 />
        </IconButton>
      </li>
    );
  }
  return (
    <li className="py-2">
      <form
        className="flex items-start gap-2"
        onKeyDown={(e) => e.key === "Escape" && setText(null)}
        onSubmit={async (e) => {
          e.preventDefault();
          if (await attempt(() => api.updateMemory(m.id, text))) setText(null);
        }}
      >
        <textarea aria-label="Memory" autoFocus rows={2} value={text} onChange={(e) => setText(e.target.value)} className="min-w-0 flex-1 rounded-md border border-line-strong bg-raised px-2.5 py-1.5" />
        <Button type="submit">Save</Button>
        <Button look="quiet" onClick={() => setText(null)}>
          Cancel
        </Button>
      </form>
    </li>
  );
}
