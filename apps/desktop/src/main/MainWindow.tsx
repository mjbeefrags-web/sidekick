import { listen } from "@tauri-apps/api/event";
import { Brain, History, Settings2, ShieldQuestion, SquarePen, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { MessageBox, ModePicker, modes, ProblemLine, SendButton, ShareQuestion, useComposer } from "../chat/Composer";
import { AddMenu, Tray } from "../chat/context";
import { DestinationIcon, whereTo } from "../chat/Destination";
import { Thread } from "../chat/Thread";
import { groupByDay } from "../lib/format";
import { api } from "../lib/ipc";
import { attempt, notify, refreshTarget, setMode, useStore } from "../lib/store";
import type { ConversationSummary, Route } from "../lib/types";
import { Settings } from "../settings/Settings";
import { Button, Confirm, cx, IconButton, useWindowKeys } from "../ui/controls";
import { Notices } from "../ui/Notices";
import { UpdateButton } from "../ui/UpdateButton";
import { ActivityView } from "./ActivityView";
import { MemoryView } from "./MemoryView";
import { Onboarding } from "./Onboarding";

export function MainWindow() {
  const onboarded = useStore((s) => s.snapshot?.settings.onboarded);
  const [route, setRoute] = useState<Route>({ view: "conversation", id: null });

  useEffect(() => {
    const go = () => void api.takeRoute().then((r) => r && setRoute(r), () => undefined);
    const off = listen("navigate", go);
    const onFocus = () => void refreshTarget();
    window.addEventListener("focus", onFocus);
    go();
    return () => {
      void off.then((f) => f());
      window.removeEventListener("focus", onFocus);
    };
  }, []);

  const recovered = useStore((s) => s.snapshot?.app.recovered);
  useEffect(() => {
    if (recovered) notify("Sidekick's data was damaged, so it went back to its last backup. The newest conversations may be missing.", true);
  }, [recovered]);

  useWindowKeys((e) => {
    if (!onboarded || !e.ctrlKey || e.altKey || e.shiftKey) return;
    if (e.key === ",") setRoute({ view: "settings", id: null });
    if (e.key === "n") setRoute({ view: "conversation", id: null });
  });

  if (!onboarded) return <Onboarding />;
  return (
    <div className="flex h-screen">
      <Sidebar route={route} go={setRoute} />
      <main className="flex min-w-0 flex-1 flex-col">
        {route.view === "conversation" && <ConversationView key={route.id ?? "new"} id={route.id} go={setRoute} />}
        {route.view === "settings" && <Settings section={route.id} go={(id) => setRoute({ view: "settings", id })} />}
        {route.view === "activity" && <ActivityView go={setRoute} />}
        {route.view === "memory" && <MemoryView />}
      </main>
      <Notices />
    </div>
  );
}

function Sidebar({ route, go }: { route: Route; go: (r: Route) => void }) {
  const recent = useStore((s) => s.list);
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<ConversationSummary[] | null>(null);
  const [deleting, setDeleting] = useState<ConversationSummary | null>(null);
  const running = useStore((s) => s.snapshot?.running) ?? [];
  const approvals = useStore((s) => s.snapshot?.approvals) ?? [];
  const search = useRef<HTMLInputElement>(null);

  useWindowKeys((e) => {
    if (e.ctrlKey && !e.altKey && e.key === "f") {
      e.preventDefault();
      search.current?.focus();
    }
  });

  useEffect(() => {
    if (!query.trim()) {
      setFound(null);
      return;
    }
    let current = true;
    const t = setTimeout(() => api.conversations(query, 100).then((r) => current && setFound(r), () => undefined), 120);
    return () => {
      current = false;
      clearTimeout(t);
    };
  }, [query, recent]);

  const list = found ?? recent;
  const nav = [
    { view: "activity", label: "Activity", icon: History },
    { view: "memory", label: "Memory and notes", icon: Brain },
    { view: "settings", label: "Settings", icon: Settings2 },
  ] as const;

  return (
    <nav aria-label="Sidekick" className="flex w-60 shrink-0 flex-col border-r border-line max-[720px]:w-48">
      <div className="space-y-2 p-3">
        <Button className="w-full justify-start" onClick={() => go({ view: "conversation", id: null })} title="Ctrl+N">
          <SquarePen aria-hidden className="size-4" />
          New conversation
        </Button>
        <input
          ref={search}
          type="search"
          aria-label="Search conversations"
          title="Ctrl+F"
          placeholder="Search conversations"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="h-8 w-full rounded-md border border-line-strong bg-raised px-2.5"
        />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
        {list.length === 0 && <p className="px-2 py-1 text-muted">{found ? "Nothing matches that." : "Your conversations will be listed here."}</p>}
        {groupByDay(list).map((g) => (
          <section key={g.name} aria-label={g.name} className="mb-3">
            <h2 className="px-2 pb-1 text-note text-muted">{g.name}</h2>
            <ul>
              {g.items.map((x) => {
                const here = route.view === "conversation" && route.id === x.id;
                const asks = approvals.some((p) => p.conversationId === x.id);
                return (
                  <li key={x.id} className={cx("group flex items-center rounded-md", here ? "bg-hover" : "hover:bg-hover")}>
                    <button type="button" aria-current={here ? "page" : undefined} onClick={() => go({ view: "conversation", id: x.id })} className="flex h-8 min-w-0 flex-1 items-center gap-2 rounded-md px-2 text-start">
                      {asks && <ShieldQuestion aria-label="Needs your answer" className="size-4 shrink-0 text-away" />}
                      {!asks && running.includes(x.id) && <span role="img" aria-label="Answering" className="h-3.5 w-[3px] shrink-0 animate-[working_1.2s_ease-in-out_infinite] rounded-full bg-ink" />}
                      <span dir="auto" className="truncate">
                        {x.title}
                      </span>
                    </button>
                    <IconButton label={`Delete ${x.title}`} onClick={() => setDeleting(x)} className="size-7 opacity-0 group-focus-within:opacity-100 group-hover:opacity-100">
                      <Trash2 />
                    </IconButton>
                  </li>
                );
              })}
            </ul>
          </section>
        ))}
      </div>
      <UpdateButton className="mx-3 mb-3" />
      <ul className="border-t border-line p-2">
        {nav.map((n) => (
          <li key={n.view}>
            <button
              type="button"
              aria-current={route.view === n.view ? "page" : undefined}
              onClick={() => go({ view: n.view, id: null })}
              className={cx("flex h-8 w-full items-center gap-2 rounded-md px-2", route.view === n.view ? "bg-hover" : "text-muted hover:bg-hover hover:text-ink")}
            >
              <n.icon aria-hidden className="size-4" />
              {n.label}
            </button>
          </li>
        ))}
      </ul>
      {deleting && (
        <Confirm
          title="Delete this conversation?"
          action="Delete"
          onClose={() => setDeleting(null)}
          onConfirm={() => {
            void attempt(() => api.deleteConversation(deleting.id), "Conversation deleted");
            if (route.id === deleting.id) go({ view: "conversation", id: null });
          }}
        >
          <p>"{deleting.title}" is removed from this PC for good, including the attachments stored with it.</p>
        </Confirm>
      )}
    </nav>
  );
}

function ConversationView({ id, go }: { id: string | null; go: (r: Route) => void }) {
  const mode = useStore((s) => s.mode);
  const target = useStore((s) => s.target);
  const box = useRef<HTMLTextAreaElement>(null);
  const c = useComposer(id, (sent) => {
    if (sent && sent !== id) go({ view: "conversation", id: sent });
  });
  useEffect(() => box.current?.focus(), []);

  useWindowKeys((e) => {
    const digit = /^Digit([1-3])$/.exec(e.code)?.[1];
    if (e.key === "Escape" && c.running) c.stop();
    if (e.ctrlKey && !e.altKey && digit) {
      e.preventDefault();
      setMode(modes[Number(digit) - 1]!.value);
    }
  });

  const placeholder = id && mode === "ask" ? "Ask a follow-up" : modes.find((m) => m.value === mode)!.placeholder;
  const composer = (
    <div className="mx-auto w-full max-w-[46rem] px-6 pb-4">
      <div className="rounded-xl border border-line-strong bg-raised focus-within:border-ink">
        <Tray className="px-3 pt-3" />
        <MessageBox ref={box} label={placeholder} placeholder={placeholder} value={c.text} onChange={c.setText} onSend={() => !c.running && void c.send()} className="px-3.5 pt-3 pb-2 text-body" />
        <div className="flex items-center gap-2 px-2 pb-2">
          <ModePicker />
          {mode !== "remember" && <AddMenu onDone={() => box.current?.focus()} />}
          <span className="flex-1" />
          <SendButton c={c} />
        </div>
      </div>
      <div className="mt-2 flex min-h-5 items-center gap-2 px-1 text-note text-muted">
        {c.problem ? (
          <ProblemLine problem={c.problem} />
        ) : (
          <>
            <DestinationIcon target={target} />
            <button type="button" title="Change the model" className="truncate rounded hover:text-ink" onClick={() => go({ view: "settings", id: "models" })}>
              {mode === "remember" ? "Saved on this PC. No model is used" : whereTo(target)}
            </button>
          </>
        )}
      </div>
    </div>
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col" data-destination={target?.model?.destination}>
      {id ? <Thread id={id} onAnswered={() => box.current?.focus()} className="mx-auto w-full max-w-[46rem] px-6 pt-8 pb-6" /> : <Empty />}
      {composer}
      <ShareQuestion problem={c.shares} onConfirm={() => void c.send(true)} onClose={c.dropProblem} />
    </div>
  );
}

function Empty() {
  const shortcut = useStore((s) => s.snapshot?.shortcut);
  const target = useStore((s) => s.target);
  return (
    <div className="mx-auto flex w-full max-w-[46rem] flex-1 flex-col justify-end px-6 pb-6">
      <h1 className="text-title font-semibold">What are you working on?</h1>
      <p className="mt-1 max-w-prose text-body text-muted">
        Ask a question, or add a file or your clipboard first. Sidekick sees only what you add
        {shortcut?.active && ", and you can open it from any app with the shortcut"}.
      </p>
      {target && !target.ready && target.problem && (
        <div className="mt-4 flex items-center justify-between gap-4 rounded-lg border border-line-strong bg-raised p-3 pl-4">
          <p>{target.problem}</p>
          <Button onClick={() => void api.openMain({ view: "settings", id: "providers" })}>Set it up</Button>
        </div>
      )}
    </div>
  );
}
