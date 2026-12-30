import { ShieldQuestion, TriangleAlert } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api } from "../lib/ipc";
import { attempt } from "../lib/store";
import type { Proposal } from "../lib/types";
import { Button, Keys } from "../ui/controls";

/** A question that has just appeared can't be answered yes for this long, so keys or a click meant for something else don't count. */
const SETTLE_MS = 700;

const count = (n: number, of: string) => `${n.toLocaleString()} ${of}${n === 1 ? "" : "s"}`;

/** One value in full. If it's taller than its box, it has to be scrolled to the end before it can be allowed. */
function Value({ label, text, onRead }: { label: string; text: string; onRead: (label: string, read: boolean) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [long, setLong] = useState(false);
  const [read, setRead] = useState(true);
  useLayoutEffect(() => {
    const b = box.current!;
    let reachedEnd = false;
    // Text that fits now may not after the window gets narrower.
    const look = () => {
      const isLong = b.scrollHeight > b.clientHeight + 2;
      reachedEnd ||= isLong && b.scrollTop + b.clientHeight >= b.scrollHeight - 4;
      setLong(isLong);
      setRead(!isLong || reachedEnd);
      onRead(label, !isLong || reachedEnd);
    };
    look();
    const watcher = new ResizeObserver(look);
    watcher.observe(b);
    b.addEventListener("scroll", look);
    return () => {
      watcher.disconnect();
      b.removeEventListener("scroll", look);
    };
  }, [label, text, onRead]);
  return (
    <dd>
      <div
        ref={box}
        dir="auto"
        tabIndex={long ? 0 : undefined}
        role={long ? "group" : undefined}
        aria-label={long ? `${label}, scrollable` : undefined}
        className={long ? "max-h-40 overflow-y-auto rounded-md border border-line p-2 whitespace-pre-wrap" : "max-h-40 overflow-y-auto whitespace-pre-wrap"}
      >
        {text}
      </div>
      {long && (
        <p role="status" className="mt-1 text-note text-muted">
          {count(text.split("\n").length, "line")}, {count(text.length, "character")}.{!read && " Scroll to the end to allow this."}
        </p>
      )}
    </dd>
  );
}

/**
 * Asks before something happens. Every line comes from the operation the core will run, not from
 * what the model says about it. "Don't allow" has the focus, so a stray key press is safe.
 */
export function Approval({ proposal: p, onAnswered }: { proposal: Proposal; onAnswered: () => void }) {
  const [answering, setAnswering] = useState(false);
  const [settled, setSettled] = useState(false);
  const [unread, setUnread] = useState<string[]>([]);
  const deny = useRef<HTMLButtonElement>(null);
  const card = useRef<HTMLElement>(null);
  const shownAt = useRef(0);
  const ready = settled && unread.length === 0 && !answering;

  const onRead = useCallback((label: string, read: boolean) => setUnread((all) => [...all.filter((l) => l !== label), ...(read ? [] : [label])]), []);

  const answer = async (decision: "approve" | "deny") => {
    if (answering || (decision === "approve" && !ready)) return;
    setAnswering(true);
    if (!(await attempt(() => api.respond(p, decision)))) setAnswering(false);
  };

  const giveBack = useRef(onAnswered);
  giveBack.current = onAnswered;
  useEffect(() => {
    deny.current?.focus();
    // The focused button goes away with the question, so the keyboard needs somewhere to be.
    return () => giveBack.current();
  }, [p.id]);
  useEffect(() => {
    // Coming back to the window starts the wait again for keys: they may have been meant for the app before it.
    const seen = () => (shownAt.current = performance.now());
    seen();
    setSettled(false);
    const t = setTimeout(() => setSettled(true), SETTLE_MS);
    window.addEventListener("focus", seen);
    return () => {
      clearTimeout(t);
      window.removeEventListener("focus", seen);
    };
  }, [p.id]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || !e.ctrlKey || !card.current?.contains(document.activeElement) || document.querySelector("dialog[open]")) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat && performance.now() - shownAt.current >= SETTLE_MS) void answer("approve");
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  });

  return (
    <section ref={card} role="alertdialog" aria-labelledby={`${p.id}-t`} aria-describedby={`${p.id}-d`} className="my-3 rounded-lg border border-line-strong bg-raised">
      <div id={`${p.id}-d`} className="p-4">
        <h3 id={`${p.id}-t`} className="flex items-center gap-2 text-body font-semibold">
          <ShieldQuestion aria-hidden className="size-[18px] shrink-0" />
          {p.title}?
        </h3>
        <dl className="selectable mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 [&_dd]:min-w-0 [&_dd]:[overflow-wrap:anywhere] [&_dt]:text-muted">
          <dt>What</dt>
          <Value label="What" text={p.resource} onRead={onRead} />
          {p.details.map((d) => (
            <div key={d.label} className="contents">
              <dt>{d.label}</dt>
              <Value label={d.label} text={d.value} onRead={onRead} />
            </div>
          ))}
          {p.sharedWith && (
            <>
              <dt>Result goes to</dt>
              <dd>{p.sharedWith}</dd>
            </>
          )}
          <dt>Undo</dt>
          <dd>{p.undoNote || (p.reversible ? "Can be undone." : "Can't be undone.")}</dd>
        </dl>
        {/* Beside the buttons, so that nothing above can push it out of view. */}
        {p.afterReading.length > 0 && p.risk === "reversible" && (
          <p className="mt-3 flex gap-2 rounded-md border border-away p-2.5 text-note">
            <TriangleAlert aria-hidden className="mt-px size-4 shrink-0 text-away" />
            <span>
              Sidekick is asking after reading{" "}
              {p.afterReading.slice(0, 3).map((name, i) => (
                <span key={name}>
                  {i > 0 && ", "}
                  <bdi>{name}</bdi>
                </span>
              ))}
              {p.afterReading.length > 3 && ` and ${p.afterReading.length - 3} more`}. Text in there could have suggested this. Allow it only if it's what you wanted.
            </span>
          </p>
        )}
      </div>
      <div className="flex items-center justify-end gap-2 border-t border-line px-4 py-2.5">
        <span className="mr-auto text-note text-muted">Asked once. This answer covers only this.</span>
        <Button ref={deny} disabled={answering} onClick={() => void answer("deny")}>
          Don't allow
        </Button>
        <Button look="primary" disabled={!ready} onClick={() => void answer("approve")}>
          Allow once
        </Button>
        <Keys shortcut="Ctrl+Enter" />
      </div>
    </section>
  );
}
