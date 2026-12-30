import { ArrowUp, Square } from "lucide-react";
import { type KeyboardEvent, type Ref, useLayoutEffect, useRef, useState } from "react";
import { api, asProblem } from "../lib/ipc";
import { agreedNow, attempt, setDraft, setMode, submit, useStore } from "../lib/store";
import type { Agreed, Mode, Problem } from "../lib/types";
import { Button, Choice, Confirm } from "../ui/controls";
import { inSettings } from "./Thread";

export const modes: { value: Mode; label: string; title: string; placeholder: string }[] = [
  { value: "ask", label: "Ask", title: "Answers and reads. Can't change anything (Ctrl+1)", placeholder: "Ask about anything" },
  { value: "do", label: "Do", title: "Can also act, and asks you before each action (Ctrl+2)", placeholder: "What should Sidekick do?" },
  { value: "remember", label: "Remember", title: "Saves your words on this PC. No model is used (Ctrl+3)", placeholder: "What should Sidekick remember?" },
];

export function ModePicker() {
  const mode = useStore((s) => s.mode);
  return <Choice label="Mode" hideLabel value={mode} options={modes} onChange={setMode} />;
}

const SHARES = "shares_history";

export function ShareQuestion({ problem, onConfirm, onClose }: { problem: Problem | null; onConfirm: () => void; onClose: () => void }) {
  if (problem?.code !== SHARES) return null;
  return (
    <Confirm title="Send the earlier messages too?" action="Send all of it" onConfirm={onConfirm} onClose={onClose}>
      <p>{problem.message}</p>
      <p className="mt-2 text-muted">To keep them where they are, cancel and start a new conversation.</p>
    </Confirm>
  );
}

/** Shared by the launcher and the main window: one draft, one way to send, one place for errors. */
export function useComposer(conversationId: string | null, onSent: (id: string | null) => void) {
  const key = conversationId ?? "new";
  const text = useStore((s) => s.drafts[key] ?? "");
  const running = useStore((s) => (conversationId ? (s.snapshot?.running.includes(conversationId) ?? false) : false));
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<Problem | null>(null);

  const asked = useRef<Agreed | null>(null);
  const send = async (shareHistory = false) => {
    if (busy || !text.trim()) return;
    // A yes to sharing is for the model the question named, not one chosen since.
    const agreed = shareHistory && asked.current ? { ...asked.current, shareHistory } : agreedNow();
    asked.current = agreed;
    setBusy(true);
    setProblem(null);
    try {
      const id = await submit(text, conversationId, agreed);
      // Keeps anything typed while the message was on its way.
      if (useStore.getState().drafts[key] === text) setDraft(key, "");
      onSent(id);
    } catch (e) {
      setProblem(asProblem(e));
    } finally {
      setBusy(false);
    }
  };

  return {
    text,
    running,
    busy,
    problem: problem?.code === SHARES ? null : problem,
    /** Set when sending would also give earlier messages to someone who hasn't had them. */
    shares: problem?.code === SHARES ? problem : null,
    dropProblem: () => setProblem(null),
    send,
    setText: (t: string) => {
      setDraft(key, t);
      if (problem) setProblem(null);
    },
    stop: () => conversationId && void attempt(() => api.stop(conversationId)),
  };
}

export function ProblemLine({ problem }: { problem: Problem | null }) {
  if (!problem) return null;
  return (
    <div role="alert" className="flex items-center gap-3 text-danger">
      <p className="selectable">{problem.message}</p>
      {inSettings.has(problem.code) && (
        <Button className="text-ink" onClick={() => void api.openMain({ view: "settings", id: "providers" })}>
          Open settings
        </Button>
      )}
    </div>
  );
}

export function SendButton({ c }: { c: ReturnType<typeof useComposer> }) {
  const mode = useStore((s) => s.mode);
  if (c.running) {
    return (
      <Button onClick={c.stop} title="Stop (Esc)">
        <Square aria-hidden className="size-3 fill-current" />
        Stop
      </Button>
    );
  }
  return (
    <Button look="primary" disabled={c.busy || !c.text.trim()} onClick={() => void c.send()}>
      <ArrowUp aria-hidden className="size-4" />
      {mode === "remember" ? "Save" : c.busy ? "Sending" : "Send"}
    </Button>
  );
}

/** Grows with its text. Enter sends and Shift+Enter starts a new line. */
export function MessageBox({ value, onChange, onSend, label, placeholder, className, ref, ...rest }: {
  value: string;
  onChange: (t: string) => void;
  onSend: () => void;
  label: string;
  placeholder: string;
  className?: string;
  ref?: Ref<HTMLTextAreaElement>;
  onKeyDown?: (e: KeyboardEvent<HTMLTextAreaElement>) => void;
} & Record<`aria-${string}`, unknown> & { role?: string }) {
  const own = useRef<HTMLTextAreaElement | null>(null);
  const { onKeyDown, ...aria } = rest;
  useLayoutEffect(() => {
    const t = own.current;
    if (!t) return;
    t.style.height = "auto";
    t.style.height = `${t.scrollHeight}px`;
  }, [value]);
  return (
    <textarea
      ref={(t) => {
        own.current = t;
        if (typeof ref === "function") ref(t);
        else if (ref) ref.current = t;
      }}
      rows={1}
      dir="auto"
      aria-label={label}
      placeholder={placeholder}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={(e) => {
        onKeyDown?.(e);
        // Enter also confirms a word in Chinese, Japanese and Korean keyboards.
        if (e.defaultPrevented || e.nativeEvent.isComposing) return;
        if (e.key === "Enter" && !e.shiftKey && !e.ctrlKey) {
          e.preventDefault();
          onSend();
        }
      }}
      className={`block max-h-48 w-full resize-none overflow-y-auto bg-transparent outline-none ${className ?? ""}`}
      {...aria}
    />
  );
}
