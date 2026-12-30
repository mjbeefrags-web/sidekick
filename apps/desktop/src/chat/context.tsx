import { Activity, AppWindow, Brain, Camera, ClipboardPaste, FileText, FolderPlus, Plus, Scan, Type, X } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { type ReactNode, useEffect, useState } from "react";
import { api, asProblem } from "../lib/ipc";
import { count } from "../lib/format";
import { attempt, useStore } from "../lib/store";
import type { ContextContents, ContextKind, SentContext } from "../lib/types";
import { cx, Dialog } from "../ui/controls";

const icons: Record<ContextKind, typeof FileText> = {
  text: Type,
  clipboard: ClipboardPaste,
  capture: Camera,
  window: AppWindow,
  file: FileText,
  system: Activity,
};

/** Every way to attach something. Each reads once, when chosen, and never on its own. */
export const sources = [
  { id: "clipboard", label: "What's on your clipboard", icon: ClipboardPaste, run: api.attachClipboard },
  { id: "file", label: "Files", icon: FolderPlus, run: api.attachFile },
  { id: "window-capture", label: "A picture of the window you were using", icon: Camera, run: api.attachWindowCapture },
  { id: "pick", label: "A window or screen you pick", icon: Scan, run: api.attachPickedCapture },
  { id: "window", label: "Only that window's title", icon: AppWindow, run: api.attachActiveWindow },
  { id: "system", label: "Processor, memory and graphics use", icon: Activity, run: api.attachSystemStatus },
] as const;

export function AddMenu({ onDone }: { onDone?: () => void }) {
  const [busy, setBusy] = useState(false);
  return (
    <DropdownMenu.Root modal={false}>
      <DropdownMenu.Trigger
        aria-label="Add context"
        title="Add context"
        disabled={busy}
        className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2 font-medium text-muted hover:bg-hover hover:text-ink data-[state=open]:bg-hover"
      >
        <Plus aria-hidden className="size-4" />
        {busy ? "Adding" : "Add"}
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          side="top"
          align="start"
          sideOffset={6}
          collisionPadding={8}
          onKeyDown={(e) => e.stopPropagation()}
          onCloseAutoFocus={(e) => {
            if (onDone) {
              e.preventDefault();
              onDone();
            }
          }}
          className="z-30 min-w-72 rounded-lg border border-line bg-raised p-1 shadow-xl"
        >
          {sources.map((s) => (
            <DropdownMenu.Item
              key={s.id}
              onSelect={async () => {
                setBusy(true);
                await attempt(s.run);
                setBusy(false);
              }}
              className="flex h-8 items-center gap-2.5 rounded-[5px] px-2 outline-none data-highlighted:bg-hover"
            >
              <s.icon aria-hidden className="size-4 text-muted" />
              {s.label}
            </DropdownMenu.Item>
          ))}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

function Chip({ icon: Icon, label, title, onOpen, onRemove }: { icon: typeof FileText; label: string; title: string; onOpen?: () => void; onRemove?: () => void }) {
  return (
    <li className="flex h-7 max-w-64 items-center rounded-md border border-line bg-raised">
      <button type="button" onClick={onOpen} title={title} aria-label={`${label}. See what's included`} className="flex h-full min-w-0 items-center gap-1.5 rounded-md pr-2 pl-2 text-note hover:bg-hover">
        <Icon aria-hidden className="size-3.5 shrink-0 text-muted" />
        <span className="truncate">{label}</span>
      </button>
      {onRemove && (
        <button type="button" onClick={onRemove} aria-label={`Remove ${label}`} title="Remove" className="grid h-full w-6 shrink-0 place-items-center rounded-md text-muted hover:bg-hover hover:text-ink">
          <X aria-hidden className="size-3.5" />
        </button>
      )}
    </li>
  );
}

/** Everything that will go along with the next message, each item readable and removable. */
export function Tray({ className }: { className?: string }) {
  const items = useStore((s) => s.snapshot?.context) ?? [];
  const memories = useStore((s) => (s.snapshot?.settings.useMemory && s.includeMemory && s.mode !== "remember" ? s.snapshot.memories : 0));
  const [viewing, setViewing] = useState<string | null>(null);
  if (items.length === 0 && memories === 0) return null;
  return (
    <>
      <ul aria-label="Included with your message" className={cx("flex flex-wrap gap-1.5", className)}>
        {items.map((i) => (
          <Chip key={i.id} icon={icons[i.kind]} label={i.label} title={i.detail} onOpen={() => setViewing(i.id)} onRemove={() => void attempt(() => api.removeContext(i.id))} />
        ))}
        {memories > 0 && (
          <Chip
            icon={Brain}
            label={count(memories, "memory", "memories")}
            title="Things you asked Sidekick to remember"
            onOpen={() => void attempt(() => api.openMain({ view: "memory", id: null }))}
            onRemove={() => useStore.setState({ includeMemory: false })}
          />
        )}
      </ul>
      {viewing && <Inspector id={viewing} onClose={() => setViewing(null)} />}
    </>
  );
}

function Contents({ detail, text, note }: { detail: string; text: string; note?: ReactNode }) {
  return (
    <>
      <p className="mb-3 text-muted">
        {detail}. {text ? count(text.length, "character") : "No text"}.{note}
      </p>
      {text && <pre dir="auto" tabIndex={0} className="selectable max-h-80 overflow-auto rounded-md border border-line bg-raised p-3 font-mono text-note whitespace-pre-wrap [overflow-wrap:anywhere]">{text}</pre>}
    </>
  );
}

/** Shows exactly what will be sent, read back from the core instead of kept in the page. */
function Inspector({ id, onClose }: { id: string; onClose: () => void }) {
  const [item, setItem] = useState<ContextContents | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const seesPictures = useStore((s) => s.target?.model?.vision ?? false);
  useEffect(() => {
    api.readContext(id).then(setItem, (e) => setProblem(asProblem(e).message));
  }, [id]);
  return (
    <Dialog title={item?.label ?? "Attachment"} onClose={onClose} wide>
      {problem && <p className="text-danger">{problem}</p>}
      {item && (
        <>
          {item.image && <img src={item.image} alt="What will be sent" className="mb-3 max-h-72 rounded-md border border-line" />}
          <Contents
            detail={item.detail}
            text={item.text}
            note={
              <>
                {item.truncated && " It was too long, so the end is left out."}
                {item.image && !seesPictures && " The chosen model can't see pictures, so only the text below is sent."}
              </>
            }
          />
        </>
      )}
    </Dialog>
  );
}

/** What went along with a message that was already sent. */
export function SentItems({ items }: { items: SentContext[] }) {
  const [viewing, setViewing] = useState<SentContext | null>(null);
  if (items.length === 0) return null;
  return (
    <>
      <ul aria-label="Sent with this message" className="mt-2 flex flex-wrap gap-1.5">
        {items.map((i) => (
          <Chip key={i.id} icon={icons[i.kind]} label={i.label} title={i.detail} onOpen={() => setViewing(i)} />
        ))}
      </ul>
      {viewing && (
        <Dialog title={viewing.label} onClose={() => setViewing(null)} wide>
          <Contents detail={viewing.detail} text={viewing.text} note={viewing.hadImage && " The picture itself isn't kept."} />
        </Dialog>
      )}
    </>
  );
}
