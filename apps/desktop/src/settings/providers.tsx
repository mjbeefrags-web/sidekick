import { Check, Cloud, Monitor, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { places } from "../chat/Destination";
import { CopyButton } from "../chat/Markdown";
import { count } from "../lib/format";
import { api, asProblem } from "../lib/ipc";
import { attempt, useStore } from "../lib/store";
import type { ModelInfo, Problem, Settings } from "../lib/types";
import { Button, cx, TextInput } from "../ui/controls";

export function useSettings() {
  const settings = useStore((s) => s.snapshot!.settings);
  const save = useCallback((change: Partial<Settings>) => attempt(() => api.saveSettings({ ...useStore.getState().snapshot!.settings, ...change })), []);
  return { settings, save };
}

export function useModels(provider: "ollama" | "anthropic", enabled = true) {
  const [models, setModels] = useState<ModelInfo[] | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const check = useCallback(async () => {
    setBusy(true);
    setProblem(null);
    try {
      setModels(await api.models(provider));
    } catch (e) {
      setModels(null);
      setProblem(asProblem(e));
    } finally {
      setBusy(false);
    }
  }, [provider]);
  useEffect(() => {
    if (enabled) void check();
  }, [check, enabled]);
  return { models, problem, busy, check };
}

function Command({ text }: { text: string }) {
  return (
    <span className="mt-2 flex w-fit items-center gap-1 rounded-md border border-line bg-raised pl-2.5">
      <code className="selectable font-mono text-note">{text}</code>
      <CopyButton text={text} label="Copy command" />
    </span>
  );
}

export function ModelList({ models, value, onChoose }: { models: ModelInfo[]; value: string; onChoose: (m: ModelInfo) => void }) {
  return (
    <fieldset>
      <legend className="sr-only">Model</legend>
      <div className="max-h-72 divide-y divide-line overflow-y-auto rounded-lg border border-line">
        {models.map((m) => {
          const { icon: Icon, name } = places[m.destination];
          const abilities = [m.tools ? "Can use tools" : "Can't use tools, so it can only talk", m.vision ? "sees pictures" : "reads text only"];
          return (
            <label key={m.id} className={cx("flex items-center gap-3 px-3 py-2 hover:bg-hover has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-ink", m.id === value && "bg-hover")}>
              <input type="radio" name="model" className="size-4 accent-(--c-ink)" checked={m.id === value} onChange={() => onChoose(m)} />
              <span className="min-w-0 flex-1">
                <span className="block truncate font-medium">{m.label}</span>
                <span className="block text-note text-muted">{abilities.join(", ")}</span>
              </span>
              <span data-destination={m.destination} className="flex items-center gap-1.5 text-note text-muted">
                <Icon aria-hidden className="size-3.5 text-accent" />
                Runs {name}
              </span>
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}

export function OllamaSetup() {
  const { settings, save } = useSettings();
  const { models, problem, busy, check } = useModels("ollama");
  const [url, setUrl] = useState(settings.ollamaUrl);
  const [consent, setConsent] = useState<ModelInfo | null>(null);
  const local = models?.filter((m) => m.destination === "local") ?? [];

  const plain = consent?.destination === "network" && settings.ollamaUrl.startsWith("http:");

  const choose = (m: ModelInfo) => {
    const allowed = settings.ollamaConsent.some((x) => x.url === settings.ollamaUrl && x.model === m.id && x.destination === m.destination);
    if (m.destination !== "local" && !allowed) setConsent(m);
    else void save({ provider: "ollama", ollamaModel: m.id });
  };

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between gap-4">
        <p role="status" className={problem ? "text-danger" : "text-muted"}>
          {busy ? "Looking for Ollama" : problem ? problem.message : models ? `Ollama is running with ${count(models.length, "model")}.` : ""}
        </p>
        <Button onClick={() => void check()} disabled={busy}>
          <RefreshCw aria-hidden className="size-3.5" />
          Check again
        </Button>
      </div>
      {problem?.code === "provider_offline" && (
        <div className="rounded-lg border border-line p-4">
          <p>Ollama is a free app that runs models on your own PC. If it's installed, start it from the Start menu. If not, get it from its website.</p>
          <Button className="mt-3" onClick={() => void attempt(() => api.openLink("https://ollama.com/download"))}>
            Open ollama.com
          </Button>
        </div>
      )}
      {models && models.length === 0 && (
        <div className="rounded-lg border border-line p-4">
          <p>Ollama has no models yet. Sidekick never downloads one by itself. This one works well with 8 GB of graphics memory, and is about a 5 GB download:</p>
          <Command text="ollama pull qwen3:8b" />
        </div>
      )}
      {models && models.length > 0 && <ModelList models={models} value={settings.provider === "ollama" ? settings.ollamaModel : ""} onChoose={choose} />}
      {consent && (
        <div data-destination={consent.destination} className="rounded-lg border border-away p-4">
          <p className="flex gap-2">
            <Cloud aria-hidden className="mt-0.5 size-4 shrink-0 text-accent" />
            <span>
              {consent.id} runs {places[consent.destination].name}, not on this PC. Your messages and attachments would be sent there. {plain && `The connection to ${settings.ollamaUrl} isn't encrypted, so others on the way could read them. `}
              {local.length > 0 && "Models marked \"Runs on this PC\" keep them here."}
            </span>
          </p>
          <div className="mt-3 flex justify-end gap-2">
            <Button onClick={() => setConsent(null)}>Choose another</Button>
            <Button
              look="primary"
              onClick={() => {
                void save({ provider: "ollama", ollamaModel: consent.id, ollamaConsent: [...settings.ollamaConsent, { url: settings.ollamaUrl, model: consent.id, destination: consent.destination }] });
                setConsent(null);
              }}
            >
              Use it anyway
            </Button>
          </div>
        </div>
      )}
      <details>
        <summary className="w-fit rounded text-muted hover:text-ink">Ollama is at a different address</summary>
        <form
          className="mt-3 flex items-end gap-2"
          onSubmit={async (e) => {
            e.preventDefault();
            if (await save({ ollamaUrl: url })) void check();
          }}
        >
          <TextInput label="Address" value={url} onChange={(e) => setUrl(e.target.value)} className="flex-1" />
          <Button type="submit" className="h-9">
            Use address
          </Button>
        </form>
      </details>
    </div>
  );
}

export function ClaudeSetup() {
  const { settings, save } = useSettings();
  const hasKey = useStore((s) => s.snapshot!.hasKey);
  const { models, problem, busy, check } = useModels("anthropic", hasKey);
  const [key, setKey] = useState("");
  const [bad, setBad] = useState<string | null>(null);

  return (
    <div className="space-y-4">
      {hasKey ? (
        <div className="flex items-center justify-between gap-4">
          <p role="status" className={problem ? "text-danger" : "flex items-center gap-2 text-muted"}>
            {!problem && !busy && models && <Check aria-hidden className="size-4" />}
            {busy ? "Checking your key with Anthropic" : problem ? problem.message : models ? "Your key works. It's kept in Windows Credential Manager." : "Your key is kept in Windows Credential Manager."}
          </p>
          <div className="flex gap-2">
            {problem && <Button onClick={() => void check()}>Check again</Button>}
            <Button onClick={() => void attempt(api.deleteKey, "API key removed")}>Remove key</Button>
          </div>
        </div>
      ) : (
        <form
          className="flex items-start gap-2"
          onSubmit={async (e) => {
            e.preventDefault();
            try {
              await api.saveKey(key);
              setKey("");
              setBad(null);
            } catch (x) {
              setBad(asProblem(x).message);
            }
          }}
        >
          <TextInput
            label="Anthropic API key"
            type="password"
            autoComplete="off"
            value={key}
            onChange={(e) => {
              setKey(e.target.value);
              setBad(null);
            }}
            error={bad}
            note="Goes straight to Windows Credential Manager. Sidekick never shows it again or writes it to its database or logs."
            className="flex-1"
          />
          <Button type="submit" className="mt-[25px] h-9" disabled={!key.trim()}>
            Save key
          </Button>
        </form>
      )}
      <p className="text-muted">
        With Claude, your messages and what you attach are sent to Anthropic, which charges your account per use. Some models, Claude Opus 5.6 included, need 30-day data retention on that account.{" "}
        <button type="button" className="rounded underline underline-offset-2 hover:text-ink" onClick={() => void attempt(() => api.openLink("https://platform.claude.com/settings/keys"))}>
          Get a key
        </button>
      </p>
      {hasKey && models && <ModelList models={models} value={settings.provider === "anthropic" ? settings.anthropicModel : ""} onChoose={(m) => void save({ provider: "anthropic", anthropicModel: m.id })} />}
    </div>
  );
}

export function ProviderChoice({ value, onChange }: { value: "ollama" | "anthropic"; onChange: (v: "ollama" | "anthropic") => void }) {
  const options = [
    { value: "ollama", icon: Monitor, title: "On this PC, with Ollama", text: "Private and free. Your words stay here. Speed depends on your graphics card." },
    { value: "anthropic", icon: Cloud, title: "In the cloud, with Claude", text: "More capable, and sees pictures. Your messages go to Anthropic, and you pay per use." },
  ] as const;
  return (
    <fieldset className="grid gap-3 sm:grid-cols-2">
      <legend className="sr-only">Where Sidekick thinks</legend>
      {options.map((o) => (
        <label
          key={o.value}
          data-destination={o.value === "anthropic" ? "cloud" : "local"}
          className={cx("rounded-lg border p-4 has-focus-visible:outline-2 has-focus-visible:outline-ink", value === o.value ? "border-ink bg-raised" : "border-line hover:bg-hover")}
        >
          <input type="radio" name="provider" className="sr-only" checked={value === o.value} onChange={() => onChange(o.value)} />
          <span className="flex items-center gap-2 text-body font-medium">
            <o.icon aria-hidden className="size-4 text-accent" />
            {o.title}
            {value === o.value && <Check aria-hidden className="ml-auto size-4" />}
          </span>
          <span className="mt-1 block text-muted">{o.text}</span>
        </label>
      ))}
    </fieldset>
  );
}
