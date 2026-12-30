import { listen } from "@tauri-apps/api/event";
import { CornerDownLeft, Download, ExternalLink, type LucideIcon, MessageSquare, Pin, Settings2, SquarePen } from "lucide-react";
import { type KeyboardEvent, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api } from "../lib/ipc";
import { when } from "../lib/format";
import { attempt, refresh, refreshTarget, setMode, useStore } from "../lib/store";
import type { ConversationSummary } from "../lib/types";
import { MessageBox, ModePicker, modes, ProblemLine, SendButton, ShareQuestion, useComposer } from "../chat/Composer";
import { AddMenu, sources, Tray } from "../chat/context";
import { DestinationIcon, whereTo } from "../chat/Destination";
import { Thread } from "../chat/Thread";
import { cx, IconButton, useWindowKeys } from "../ui/controls";
import { Notices } from "../ui/Notices";

interface Row {
  id: string;
  icon: LucideIcon;
  label: string;
  hint?: string;
  run: () => void;
}

/** After this long, opening the launcher starts fresh instead of showing the last answer. */
const FORGET_AFTER = 5 * 60_000;
const THREAD_HEIGHT = 600;

export function Launcher() {
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [selected, setSelected] = useState(0);
  const [found, setFound] = useState<ConversationSummary[]>([]);
  const box = useRef<HTMLTextAreaElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const open = useRef(false);
  const hiddenAt = useRef(Date.now());
  const conversation = useRef(conversationId);
  conversation.current = conversationId;

  const mode = useStore((s) => s.mode);
  const target = useStore((s) => s.target);
  const updatable = useStore((s) => s.snapshot?.update.state === "available");
  const recent = useStore((s) => s.list);
  const title = useStore((s) => (conversationId ? s.open[conversationId]?.title : undefined));
  const c = useComposer(conversationId, (id) => {
    if (id) setConversationId(id);
  });

  const focusBox = useCallback(() => box.current?.focus(), []);
  const startNew = useCallback(() => {
    setConversationId(null);
    setSelected(0);
    focusBox();
  }, [focusBox]);

  useEffect(() => {
    const opened = listen("launcher-opened", () => {
      open.current = true;
      const running = useStore.getState().snapshot?.running ?? [];
      const id = conversation.current;
      if (id && Date.now() - hiddenAt.current > FORGET_AFTER && !running.includes(id)) startNew();
      setSelected(0);
      // An open approval keeps the focus it took for itself.
      if (!document.activeElement?.closest("[role=alertdialog]")) {
        focusBox();
        box.current?.select();
      }
      requestAnimationFrame(() => requestAnimationFrame(() => void api.launcherDrawn()));
      void refresh().catch(() => undefined);
      void refreshTarget();
    });
    const shown = listen<string>("show-conversation", (e) => setConversationId((id) => (!open.current || !id ? e.payload : id)));
    const hidden = listen("launcher-hidden", () => {
      open.current = false;
      hiddenAt.current = Date.now();
    });
    return () => {
      void opened.then((off) => off());
      void shown.then((off) => off());
      void hidden.then((off) => off());
    };
  }, [focusBox, startNew]);

  const query = c.text.trim();
  useEffect(() => {
    if (conversationId || query.length < 2) {
      setFound([]);
      return;
    }
    let current = true;
    const t = setTimeout(() => {
      api.conversations(query, 4).then((r) => current && setFound(r), () => undefined);
    }, 120);
    return () => {
      current = false;
      clearTimeout(t);
    };
  }, [query, conversationId]);

  const rows = useMemo<Row[]>(() => {
    if (conversationId) return [];
    const attach = sources.map<Row>((s) => ({ id: s.id, icon: s.icon, label: `Add ${s.label.charAt(0).toLowerCase()}${s.label.slice(1)}`, run: () => void attempt(s.run).then(focusBox) }));
    const go: Row[] = [
      { id: "main", icon: ExternalLink, label: "Open conversations", run: () => void api.openMain(null) },
      { id: "settings", icon: Settings2, label: "Settings", run: () => void api.openMain({ view: "settings", id: null }) },
    ];
    const chats = (list: ConversationSummary[]) =>
      list.map<Row>((x) => ({ id: x.id, icon: MessageSquare, label: x.title, hint: when(x.updatedAt), run: () => setConversationId(x.id) }));
    if (!query) return [...chats(recent.slice(0, 4)), ...attach.slice(0, 4)];
    const q = query.toLowerCase();
    const send: Row = {
      id: "send",
      icon: mode === "remember" ? Pin : CornerDownLeft,
      label: mode === "remember" ? "Save to memory" : mode === "do" ? "Ask Sidekick to do this" : "Ask Sidekick",
      run: () => void c.send(),
    };
    const matching = [...attach, ...go].filter((r) => r.label.toLowerCase().includes(q)).slice(0, 4);
    return [send, ...matching, ...chats(found)];
    // `c` changes on every render; only its text matters here.
  }, [conversationId, query, recent, found, mode, c.busy]);

  const at = Math.min(selected, Math.max(rows.length - 1, 0));

  // The window is exactly as tall as what's in it.
  useLayoutEffect(() => {
    const f = frame.current;
    if (!f) return;
    let last = 0;
    const fit = () => {
      const h = conversationId ? THREAD_HEIGHT : f.scrollHeight;
      if (h !== last) void api.resizeLauncher((last = h));
    };
    const o = new ResizeObserver(fit);
    o.observe(f);
    fit();
    return () => o.disconnect();
  }, [conversationId]);

  // On the window, so the keys work wherever the focus is.
  useWindowKeys((e) => {
    const ctrl = e.ctrlKey && !e.altKey && !e.shiftKey;
    const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
    if (e.key === "Escape") {
      e.preventDefault();
      if (c.running) c.stop();
      else void api.hideLauncher();
    } else if (ctrl && e.key === "n") {
      e.preventDefault();
      startNew();
    } else if (ctrl && e.key === "o") {
      e.preventDefault();
      void api.openMain(conversationId ? { view: "conversation", id: conversationId } : null);
    } else if (ctrl && e.key === ",") {
      e.preventDefault();
      void api.openMain({ view: "settings", id: null });
    } else if (ctrl && digit && Number(digit) <= modes.length) {
      e.preventDefault();
      setMode(modes[Number(digit) - 1]!.value);
    } else if (e.altKey && !e.ctrlKey && digit) {
      e.preventDefault();
      rows[Number(digit) - 1]?.run();
    }
  });

  const onBoxKey = (e: KeyboardEvent) => {
    if (rows.length === 0 || e.shiftKey || e.ctrlKey || e.altKey) return;
    // Arrow keys move through the list unless the text has several lines to move through.
    const oneLine = !c.text.includes("\n");
    if (e.key === "ArrowDown" && oneLine) {
      e.preventDefault();
      setSelected((at + 1) % rows.length);
    } else if (e.key === "ArrowUp" && oneLine) {
      e.preventDefault();
      setSelected((at - 1 + rows.length) % rows.length);
    }
  };

  const placeholder = conversationId ? "Ask a follow-up" : modes.find((m) => m.value === mode)!.placeholder;
  return (
    <div ref={frame} data-destination={target?.model?.destination} className={cx("flex flex-col", conversationId && "h-screen")}>
      <div className="flex items-start gap-3 px-4 pt-3.5 pb-3">
        <MessageBox
          ref={box}
          label={placeholder}
          placeholder={placeholder}
          value={c.text}
          onChange={(t) => {
            c.setText(t);
            setSelected(0);
          }}
          onSend={() => (rows[at] ? rows[at].run() : void c.send())}
          onKeyDown={onBoxKey}
          className="pt-0.5 text-lg leading-7"
          role="combobox"
          aria-expanded={rows.length > 0}
          aria-controls="rows"
          aria-activedescendant={rows[at] ? `row-${rows[at].id}` : undefined}
        />
        <ModePicker />
      </div>
      <Tray className="px-4 pb-3" />
      {c.problem && (
        <div className="px-4 pb-3">
          <ProblemLine problem={c.problem} />
        </div>
      )}
      {conversationId ? (
        <>
          <div className="flex items-center gap-1 border-t border-line py-1 pr-2 pl-4">
            <p className="min-w-0 flex-1 truncate text-note text-muted">{title}</p>
            <IconButton label="New question (Ctrl+N)" onClick={startNew}>
              <SquarePen />
            </IconButton>
            <IconButton label="Open in the main window (Ctrl+O)" onClick={() => void api.openMain({ view: "conversation", id: conversationId })}>
              <ExternalLink />
            </IconButton>
          </div>
          <Thread id={conversationId} onAnswered={focusBox} className="px-4 pt-1 pb-4" />
        </>
      ) : (
        rows.length > 0 && (
          <div id="rows" role="listbox" aria-label="Suggestions" className="border-t border-line p-1.5">
            {rows.map((r, i) => (
              <div
                key={r.id}
                id={`row-${r.id}`}
                role="option"
                aria-selected={i === at}
                onMouseMove={() => i !== at && setSelected(i)}
                onClick={r.run}
                className={cx("flex h-9 items-center gap-2.5 rounded-md px-2.5", i === at && "bg-hover")}
              >
                <r.icon aria-hidden className="size-4 shrink-0 text-muted" />
                <span dir="auto" className="min-w-0 flex-1 truncate">
                  {r.label}
                </span>
                {r.hint && <span className="text-note text-muted">{r.hint}</span>}
                {i === at ? <kbd className="font-sans text-note text-muted">Enter</kbd> : i < 9 && <kbd className="font-sans text-note text-muted">Alt+{i + 1}</kbd>}
              </div>
            ))}
          </div>
        )
      )}
      <footer data-tauri-drag-region className="flex h-11 shrink-0 items-center gap-2 border-t border-line pr-2 pl-4 text-note text-muted">
        <DestinationIcon target={target} />
        <button type="button" onClick={() => void api.openMain({ view: "settings", id: "models" })} title="Change the model" className="min-w-0 truncate rounded text-start hover:text-ink">
          {mode === "remember" ? "Saved on this PC. No model is used" : whereTo(target)}
        </button>
        <span data-tauri-drag-region className="h-full flex-1" />
        {updatable && (
          <IconButton label="A new version is ready" onClick={() => void api.openMain({ view: "settings", id: "updates" })}>
            <Download />
          </IconButton>
        )}
        {mode !== "remember" && <AddMenu onDone={focusBox} />}
        {(c.running || conversationId) && <SendButton c={c} />}
      </footer>
      <ShareQuestion problem={c.shares} onConfirm={() => void c.send(true)} onClose={c.dropProblem} />
      <Notices />
    </div>
  );
}

