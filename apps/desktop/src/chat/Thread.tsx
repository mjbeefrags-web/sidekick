import { ArrowDown, RotateCcw, Settings2 } from "lucide-react";
import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, asProblem } from "../lib/ipc";
import { agreedNow, attempt, load, notify, useStore } from "../lib/store";
import type { Agreed, Destination, Message, Phase, Problem } from "../lib/types";
import { Button, IconButton } from "../ui/controls";
import { Approval } from "./Approval";
import { ShareQuestion } from "./Composer";
import { SentItems } from "./context";
import { places } from "./Destination";
import { CopyButton, Markdown } from "./Markdown";
import { Steps } from "./Steps";

const phaseText: Record<Phase, string> = {
  connecting: "Waiting for the model",
  thinking: "Thinking",
  writing: "Writing",
  usingTool: "Using a tool",
  waitingForApproval: "Waiting for your answer below",
};

/** Problems that are fixed in Settings, not by trying again. */
export const inSettings = new Set(["no_provider", "no_key", "bad_key", "no_models", "no_model_chosen", "model_missing", "cloud_consent", "provider_offline"]);

const Question = memo(function Question({ m }: { m: Message }) {
  return (
    <article aria-label="You" className="rounded-lg bg-hover px-3.5 py-2.5">
      <p dir="auto" className="selectable text-body whitespace-pre-wrap [overflow-wrap:anywhere]">
        {m.content}
      </p>
      <SentItems items={m.context} />
    </article>
  );
});

function Source({ model, destination }: { model: string | null; destination: Destination | null }) {
  if (!model || !destination) return null;
  if (model === "demo") return <span className="text-note text-muted">Demo reply, scripted</span>;
  const { icon: Icon, name } = places[destination];
  return (
    <span data-destination={destination} className="flex min-w-0 items-center gap-1.5 text-note text-muted">
      <Icon aria-hidden className="size-3.5 shrink-0 text-accent" />
      <span className="truncate">
        {model} {name}
      </span>
    </span>
  );
}

const Reply = memo(function Reply({ m, last, phase }: { m: Message; last: boolean; phase: Phase | undefined }) {
  const live = m.status === "streaming";
  const [shares, setShares] = useState<Problem | null>(null);
  const asked = useRef<Agreed | null>(null);
  const again = async (shareHistory: boolean) => {
    const agreed = shareHistory && asked.current ? { ...asked.current, shareHistory } : agreedNow();
    asked.current = agreed;
    try {
      await api.regenerate(m.conversationId, agreed);
      await load(m.conversationId);
    } catch (e) {
      const problem = asProblem(e);
      if (problem.code === "shares_history") setShares(problem);
      else notify(problem.message, true);
    }
  };
  return (
    <article aria-label="Sidekick" aria-busy={live}>
      <Steps steps={m.steps} />
      {m.content && <Markdown text={m.content} done={!live} />}
      <ShareQuestion problem={shares} onConfirm={() => void again(true)} onClose={() => setShares(null)} />
      {live && phase !== "writing" && (
        <p role="status" className="mt-2 flex items-center gap-2 text-muted">
          <span aria-hidden className="h-4 w-[3px] animate-[working_1.2s_ease-in-out_infinite] rounded-full bg-accent" />
          {phaseText[phase ?? "connecting"]}
        </p>
      )}
      {m.error && (
        <p role={m.status === "failed" ? "alert" : undefined} className={`selectable mt-2 ${m.status === "failed" ? "text-danger" : "text-muted"}`}>
          {m.error}
        </p>
      )}
      {m.status === "stopped" && !m.error && <p className="mt-2 text-muted">You stopped this reply.</p>}
      {m.status === "interrupted" && <p className="mt-2 text-muted">Sidekick closed before this reply was finished.</p>}
      {!live && (
        <footer className="mt-1.5 -ml-2 flex items-center gap-0.5">
          {m.content && <CopyButton text={m.content} label="Copy reply" />}
          {last &&
            (m.status === "complete" ? (
              <IconButton label="Answer again" onClick={() => void again(false)}>
                <RotateCcw />
              </IconButton>
            ) : (
              <Button look="quiet" onClick={() => void again(false)}>
                <RotateCcw aria-hidden className="size-4" />
                Try again
              </Button>
            ))}
          {last && m.errorCode && inSettings.has(m.errorCode) && (
            <Button look="quiet" onClick={() => void api.openMain({ view: "settings", id: "providers" })}>
              <Settings2 aria-hidden className="size-4" />
              Open settings
            </Button>
          )}
          <span className="ml-1.5 min-w-0">
            <Source model={m.model} destination={m.destination} />
          </span>
        </footer>
      )}
    </article>
  );
});

export function Thread({ id, className, onAnswered }: { id: string; className?: string; onAnswered: () => void }) {
  const conversation = useStore((s) => s.open[id]);
  const phase = useStore((s) => s.phases[id]);
  const dropped = useStore((s) => s.dropped[id] ?? 0);
  const approvals = useStore((s) => s.snapshot?.approvals);
  const box = useRef<HTMLDivElement>(null);
  const [following, setFollowing] = useState(true);

  useEffect(() => {
    setFollowing(true);
    void attempt(() => load(id));
  }, [id]);

  const toEnd = useCallback(() => {
    const b = box.current;
    if (b) b.scrollTop = b.scrollHeight;
  }, []);
  // Follows new text unless the reader has scrolled up.
  useLayoutEffect(() => {
    if (following) toEnd();
  });

  const messages = conversation?.messages ?? [];
  const mine = approvals?.filter((p) => p.conversationId === id) ?? [];
  return (
    <div className="relative min-h-0 flex-1">
      <div
        ref={box}
        tabIndex={-1}
        onScroll={(e) => {
          const b = e.currentTarget;
          setFollowing(b.scrollHeight - b.scrollTop - b.clientHeight < 48);
        }}
        className="h-full overflow-y-auto"
      >
        <div role="log" aria-live="off" aria-label={conversation?.title ?? "Conversation"} className={className}>
          {dropped > 0 && <p className="mb-4 text-note text-muted">The {dropped} oldest messages didn't fit in this model's memory, so they weren't sent.</p>}
          <div className="space-y-5">
            {messages.map((m, i) =>
              m.role === "user" ? <Question key={m.id} m={m} /> : <Reply key={m.id} m={m} last={i === messages.length - 1} phase={m.status === "streaming" ? phase : undefined} />,
            )}
          </div>
          {mine.map((p) => (
            <Approval key={p.id} proposal={p} onAnswered={onAnswered} />
          ))}
        </div>
      </div>
      {!following && (
        <IconButton
          label="Go to the end"
          onClick={() => {
            setFollowing(true);
            toEnd();
          }}
          className="absolute bottom-3 left-1/2 -translate-x-1/2 border border-line bg-raised shadow-md"
        >
          <ArrowDown />
        </IconButton>
      )}
    </div>
  );
}
