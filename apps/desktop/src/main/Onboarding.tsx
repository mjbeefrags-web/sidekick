import { listen } from "@tauri-apps/api/event";
import { Check, Eye, FolderClosed, MousePointerClick, ShieldQuestion } from "lucide-react";
import { useEffect, useState } from "react";
import { ClaudeSetup, OllamaSetup, ProviderChoice, useSettings } from "../settings/providers";
import { ShortcutField } from "../settings/ShortcutField";
import { useStore } from "../lib/store";
import { Button } from "../ui/controls";
import { Notices } from "../ui/Notices";

const STEPS = 3;

/** Three short steps. Nothing is requested here; permissions are asked for when they're needed. */
export function Onboarding() {
  const [step, setStep] = useState(1);
  const { settings, save } = useSettings();
  const ready = useStore((s) => s.target?.ready ?? false);
  const [provider, setProvider] = useState<"ollama" | "anthropic">("ollama");
  const last = step === STEPS;

  return (
    <div className="flex h-screen flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-[42rem] px-8 pt-14 pb-8">
          <p className="mb-2 text-muted">
            Step {step} of {STEPS}
          </p>
          {step === 1 && (
            <>
              <Title text="Where should Sidekick think?" note="You can change this at any time, and use both." />
              <ProviderChoice value={provider} onChange={setProvider} />
              <div className="mt-6">{provider === "ollama" ? <OllamaSetup /> : <ClaudeSetup />}</div>
            </>
          )}
          {step === 2 && <TryShortcut />}
          {step === 3 && <WhatItSees />}
        </div>
      </div>
      <footer className="flex items-center gap-2 border-t border-line px-8 py-4">
        {step > 1 && (
          <Button look="quiet" onClick={() => setStep(step - 1)}>
            Back
          </Button>
        )}
        <span className="flex-1" />
        {step === 1 && settings.provider === "none" && (
          <Button look="quiet" onClick={() => void save({ provider: "demo" }).then(() => setStep(2))}>
            Try a demo without AI
          </Button>
        )}
        {step === 1 && !ready && (
          <Button onClick={() => setStep(2)}>Set this up later</Button>
        )}
        {(step > 1 || ready) && (
          <Button look="primary" onClick={() => (last ? void save({ onboarded: true }) : setStep(step + 1))}>
            {last ? "Start using Sidekick" : "Continue"}
          </Button>
        )}
      </footer>
      <Notices />
    </div>
  );
}

function Title({ text, note }: { text: string; note: string }) {
  return (
    <header className="mb-6">
      <h1 className="text-title font-semibold">{text}</h1>
      <p className="mt-1 text-body text-muted">{note}</p>
    </header>
  );
}

function TryShortcut() {
  const [worked, setWorked] = useState(false);
  useEffect(() => {
    const off = listen("launcher-opened", () => setWorked(true));
    return () => void off.then((f) => f());
  }, []);
  return (
    <>
      <Title text="Open it from anywhere" note="Press the shortcut now to try it. Press it again to close." />
      <ShortcutField />
      <p role="status" className="mt-4 flex h-6 items-center gap-2 text-body">
        {worked && (
          <>
            <Check aria-hidden className="size-4" />
            It works.
          </>
        )}
      </p>
    </>
  );
}

const promises = [
  { icon: Eye, title: "It sees only what you add", text: "Your clipboard, a window, a file: Sidekick looks once, when you choose it. You can read and remove each item before sending." },
  { icon: FolderClosed, title: "It reads only folders you approve", text: "None are added now. Adding one in Settings lets it see the file names there. It asks before reading what's in a file." },
  { icon: ShieldQuestion, title: "It asks before it acts", text: "Opening a page, copying text or saving a note is shown to you first, with exactly what will happen." },
  { icon: MousePointerClick, title: "You can stop it at any point", text: "Stop is always beside a running reply, and Activity lists everything it did." },
];

function WhatItSees() {
  return (
    <>
      <Title text="What Sidekick can and can't do" note="It has no permissions yet. It asks for each one when it first needs it." />
      <ul className="space-y-5">
        {promises.map((p) => (
          <li key={p.title} className="flex gap-3.5">
            <p.icon aria-hidden className="mt-0.5 size-5 shrink-0" />
            <div>
              <h2 className="text-body font-medium">{p.title}</h2>
              <p className="text-body text-muted">{p.text}</p>
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}
