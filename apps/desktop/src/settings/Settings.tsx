import { FolderClosed, Trash2 } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { api } from "../lib/ipc";
import { attempt, refresh, useStore } from "../lib/store";
import type { Folder, Policy, ProviderKind, Theme, ToolInfo, UpdateStatus } from "../lib/types";
import { Button, Choice, Confirm, cx, IconButton, Keys, Toggle } from "../ui/controls";
import { UpdateButton } from "../ui/UpdateButton";
import { ClaudeSetup, ModelList, OllamaSetup, ProviderChoice, useModels, useSettings } from "./providers";
import { ShortcutField } from "./ShortcutField";

const sections: { id: string; name: string; view: () => ReactNode }[] = [
  { id: "general", name: "General", view: General },
  { id: "providers", name: "AI providers", view: Providers },
  { id: "models", name: "Models", view: Models },
  { id: "shortcuts", name: "Keyboard shortcuts", view: Shortcuts },
  { id: "permissions", name: "Permissions", view: Permissions },
  { id: "privacy", name: "Privacy", view: Privacy },
  { id: "memory", name: "Memory", view: MemorySettings },
  { id: "appearance", name: "Appearance", view: Appearance },
  { id: "updates", name: "Updates", view: Updates },
  { id: "troubleshooting", name: "Troubleshooting", view: Troubleshooting },
  { id: "about", name: "About", view: About },
];

export function Settings({ section, go }: { section: string | null; go: (id: string) => void }) {
  const current = sections.find((s) => s.id === section) ?? sections[0]!;
  return (
    <div className="flex min-h-0 flex-1 max-[860px]:flex-col">
      <label className="hidden items-center gap-3 px-6 pt-4 max-[860px]:flex">
        Section
        <select value={current.id} onChange={(e) => go(e.target.value)} className="h-8 rounded-md border border-line-strong bg-raised px-2">
          {sections.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
      </label>
      <nav aria-label="Settings" className="w-48 shrink-0 overflow-y-auto px-3 pt-8 max-[860px]:hidden">
        <ul>
          {sections.map((s) => (
            <li key={s.id}>
              <button
                type="button"
                aria-current={s.id === current.id ? "page" : undefined}
                onClick={() => go(s.id)}
                className={cx("h-8 w-full rounded-md px-2.5 text-start", s.id === current.id ? "bg-hover font-medium" : "text-muted hover:text-ink")}
              >
                {s.name}
              </button>
            </li>
          ))}
        </ul>
      </nav>
      <div key={current.id} className="min-w-0 flex-1 overflow-y-auto">
        <div className="max-w-[40rem] px-6 pt-8 pb-12 max-[860px]:pt-4">
          <h1 className="mb-4 text-title font-semibold">{current.name}</h1>
          <current.view />
        </div>
      </div>
    </div>
  );
}

function Heading({ children, note }: { children: ReactNode; note?: ReactNode }) {
  return (
    <header className="mt-8 mb-2 first:mt-0">
      <h2 className="text-body font-semibold">{children}</h2>
      {note && <p className="text-muted">{note}</p>}
    </header>
  );
}

function General() {
  const { settings, save } = useSettings();
  const app = useStore((s) => s.snapshot!.app);
  return (
    <div className="divide-y divide-line">
      <Toggle
        label="Start with Windows"
        note={app.separate ? "Not available for a copy running from its own data folder." : "Starts quietly in the notification area, ready for the shortcut."}
        disabled={app.separate}
        checked={settings.launchAtLogin}
        onChange={(launchAtLogin) => void save({ launchAtLogin })}
      />
      <p className="py-3 text-muted">Closing the window keeps Sidekick in the notification area. To close it fully, right-click its icon there and choose Quit.</p>
    </div>
  );
}

function Providers() {
  const { settings, save } = useSettings();
  const [chosen, setChosen] = useState<"ollama" | "anthropic">(settings.provider === "anthropic" ? "anthropic" : "ollama");
  const current: Record<ProviderKind, string> = {
    none: "Nothing is chosen yet, so Sidekick can't answer.",
    ollama: `Now using Ollama${settings.ollamaModel ? ` with ${settings.ollamaModel}` : ", with no model chosen yet"}.`,
    anthropic: `Now using Claude with ${settings.anthropicModel}.`,
    demo: "Now in demo mode, with scripted replies.",
  };
  return (
    <div className="space-y-6">
      <p className="text-muted">{current[settings.provider]} Pick a model below to switch.</p>
      <ProviderChoice value={chosen} onChange={setChosen} />
      {chosen === "ollama" ? <OllamaSetup /> : <ClaudeSetup />}
      <div className="border-t border-line pt-2">
        <Toggle
          label="Demo mode"
          note="Scripted replies for trying the interface. There's no AI behind them, and every one is labelled."
          checked={settings.provider === "demo"}
          onChange={(on) => void save({ provider: on ? "demo" : settings.ollamaModel ? "ollama" : "none" })}
        />
      </div>
    </div>
  );
}

function Models() {
  const { settings, save } = useSettings();
  const hasKey = useStore((s) => s.snapshot!.hasKey);
  const claude = settings.provider === "anthropic";
  const { models } = useModels("anthropic", claude && hasKey);
  if (claude) {
    return models ? (
      <ModelList models={models} value={settings.anthropicModel} onChoose={(m) => void save({ anthropicModel: m.id })} />
    ) : (
      <p className="text-muted">Using {settings.anthropicModel}. The list of models appears when your key works.</p>
    );
  }
  return (
    <div className="space-y-6">
      <OllamaSetup />
      <div className="divide-y divide-line border-t border-line">
        <div className="flex items-start justify-between gap-6 py-3">
          <div>
            <label htmlFor="context" className="font-medium">
              How much it can take in at once
            </label>
            <p className="mt-0.5 text-note text-muted">Larger fits longer files and conversations, but uses more graphics memory and answers slower.</p>
          </div>
          <select id="context" value={settings.ollamaContext} onChange={(e) => void save({ ollamaContext: Number(e.target.value) })} className="h-8 rounded-md border border-line-strong bg-raised px-2">
            {[...new Set([4096, 8192, 16384, 32768, 65536, settings.ollamaContext])]
              .sort((a, b) => a - b)
              .map((n) => (
                <option key={n} value={n}>
                  {n.toLocaleString()} tokens
                </option>
              ))}
          </select>
        </div>
        <Toggle label="Let models think first" note="Some models can reason before answering. Answers can be better, and take much longer." checked={settings.ollamaThinking} onChange={(ollamaThinking) => void save({ ollamaThinking })} />
        {settings.ollamaConsent.length > 0 && (
          <Toggle
            label="Allow Ollama models that run elsewhere"
            note={`You allowed ${[...new Set(settings.ollamaConsent.map((x) => x.model))].join(", ")}. Turn this off to withdraw that.`}
            checked
            onChange={() => void save({ ollamaConsent: [] })}
          />
        )}
      </div>
    </div>
  );
}

const keys: [string, string][] = [
  ["Enter", "Send, or run the highlighted suggestion"],
  ["Shift+Enter", "New line"],
  ["Esc", "Stop the reply, or hide the launcher"],
  ["Alt+1", "Run a suggestion by its number, up to 9"],
  ["Ctrl+1", "Ask"],
  ["Ctrl+2", "Do"],
  ["Ctrl+3", "Remember"],
  ["Ctrl+N", "New conversation"],
  ["Ctrl+Enter", "Allow an action once, while its question has the focus"],
  ["Ctrl+O", "Open the main window, from the launcher"],
  ["Ctrl+F", "Search conversations"],
  ["Ctrl+,", "Settings"],
];

function Shortcuts() {
  return (
    <>
      <Heading note="Opens and closes the launcher from any app.">Open Sidekick</Heading>
      <ShortcutField />
      <Heading>Inside Sidekick</Heading>
      <dl className="divide-y divide-line">
        {keys.map(([k, what]) => (
          <div key={k} className="flex items-center justify-between py-2">
            <dt className="order-2">
              <Keys shortcut={k} />
            </dt>
            <dd>{what}</dd>
          </div>
        ))}
      </dl>
    </>
  );
}

const policyNames: Record<Policy, string> = { off: "Off", ask: "Ask me", allow: "Allow" };

function Permissions() {
  const [tools, setTools] = useState<ToolInfo[]>([]);
  const [folders, setFolders] = useState<Folder[]>([]);
  const snapshot = useStore((s) => s.snapshot);
  const read = useCallback(() => {
    void attempt(async () => {
      const [t, f] = await Promise.all([api.tools(), api.folders()]);
      setTools(t);
      setFolders(f);
    });
  }, []);
  useEffect(read, [read, snapshot]);

  const list = (items: ToolInfo[]) => (
    <ul className="divide-y divide-line">
      {items.map((t) => (
        <li key={t.name} className="flex items-center justify-between gap-6 py-3">
          <div>
            <p className="font-medium">{t.label}</p>
            <p className="text-note text-muted">{t.explanation}</p>
          </div>
          <Choice
            label={t.label}
            hideLabel
            value={t.policy}
            options={(t.canAlwaysAllow ? (["off", "ask", "allow"] as const) : (["off", "ask"] as const)).map((p) => ({ value: p, label: policyNames[p] }))}
            onChange={(p) => void attempt(() => api.setPolicy(t.name, p))}
          />
        </li>
      ))}
    </ul>
  );

  return (
    <>
      <Heading note="Sidekick can search and read files only in folders you add. Adding one lets it see the file names inside. Windows folders and common password and key files are left out.">Folders</Heading>
      <ul className="mb-3 divide-y divide-line">
        {folders.map((f) => (
          <li key={f.id} className="flex items-center gap-2.5 py-2">
            <FolderClosed aria-hidden className="size-4 shrink-0 text-muted" />
            <span className="selectable min-w-0 flex-1">
              <span className="block font-medium">{f.label}</span>
              <span className="block truncate text-note text-muted" title={f.path}>
                {f.path.replace(/^\\\\\?\\/, "")}
              </span>
            </span>
            <IconButton label={`Remove ${f.label}`} onClick={() => void attempt(() => api.removeFolder(f.id))}>
              <Trash2 />
            </IconButton>
          </li>
        ))}
      </ul>
      <Button onClick={() => void attempt(api.approveFolder)}>Add a folder</Button>

      <Heading note='What Sidekick may look at while answering. With "Allow", it does so without asking.'>Reading</Heading>
      {list(tools.filter((t) => t.risk !== "reversible"))}
      <Heading note="Only in Do mode. Each one is shown to you first, every time. That can't be turned off.">Acting</Heading>
      {list(tools.filter((t) => t.risk === "reversible"))}
      <p className="mt-4 text-muted">Sidekick has no tools for sending messages, buying, deleting files or changing Windows settings.</p>
    </>
  );
}

function Privacy() {
  const app = useStore((s) => s.snapshot!.app);
  const [asking, setAsking] = useState<"conversations" | "everything" | null>(null);
  return (
    <>
      <div className="max-w-prose space-y-3 text-body">
        <p>Conversations, memories, notes and activity are stored on this PC. Sidekick has no account, no server of its own and no usage tracking. It asks GitHub for new versions, which you can turn off in Updates.</p>
        <p>What you send goes only to the model named under the message box. With a model on this PC, it stays here. With Claude, it goes to Anthropic. If you switch models partway through a conversation, Sidekick asks before the new one gets the earlier messages.</p>
        <p>Sidekick never watches your screen, clipboard or files. It looks once, when you add something or allow it.</p>
      </div>
      <Heading note={<span className="selectable [overflow-wrap:anywhere]">{app.dataDir}</span>}>Where it's kept</Heading>
      <p className="text-muted">The files aren't encrypted by Sidekick. Anyone who can sign in to your Windows account can read them. The API key is separate, in Windows Credential Manager.</p>
      <Heading>Delete</Heading>
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => setAsking("conversations")}>Delete all conversations</Button>
        <Button look="danger" onClick={() => setAsking("everything")}>
          Erase everything
        </Button>
      </div>
      {asking === "conversations" && (
        <Confirm title="Delete all conversations?" action="Delete all" onClose={() => setAsking(null)} onConfirm={() => void attempt(api.deleteAllConversations, "Conversations deleted")}>
          <p>Every conversation and what was attached to it is removed from this PC for good. Memories, notes and settings stay.</p>
        </Confirm>
      )}
      {asking === "everything" && (
        <Confirm title="Erase everything?" action="Erase everything" onClose={() => setAsking(null)} onConfirm={() => void attempt(api.eraseEverything)}>
          <p>Conversations, memories, notes, activity, approved folders, settings and your API key are removed for good, and setup starts again. Only the technical logs and the window's size are kept. Your own files aren't touched.</p>
        </Confirm>
      )}
    </>
  );
}

function MemorySettings() {
  const { settings, save } = useSettings();
  const memories = useStore((s) => s.snapshot!.memories);
  return (
    <>
      <Toggle
        label="Use memories"
        note="Sends your saved memories along with each message, to whichever model you use. You can leave them out of a single message with the × beside them."
        checked={settings.useMemory}
        onChange={(useMemory) => void save({ useMemory })}
      />
      <Button className="mt-2" onClick={() => void api.openMain({ view: "memory", id: null })}>
        {memories > 0 ? `See and edit all ${memories}` : "Open memory"}
      </Button>
    </>
  );
}

const themes: { value: Theme; label: string }[] = [
  { value: "system", label: "Match Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

function Appearance() {
  const { settings, save } = useSettings();
  return (
    <div className="divide-y divide-line">
      <div className="flex items-center justify-between py-3">
        <span className="font-medium">Theme</span>
        <Choice label="Theme" hideLabel value={settings.theme} options={themes} onChange={(theme) => void save({ theme })} />
      </div>
      <Toggle label="Reduce motion" note="Turns off the few animations Sidekick has. The Windows setting for this is followed too." checked={settings.reduceMotion} onChange={(reduceMotion) => void save({ reduceMotion })} />
    </div>
  );
}

const RELEASES = "https://github.com/mjbeefrags-web/sidekick/releases";

function Updates() {
  const { settings, save } = useSettings();
  const { app, update } = useStore((s) => s.snapshot!);
  const said: Partial<Record<UpdateStatus["state"], string>> = { checking: "Looking for a newer version", current: "This is the newest version." };
  return (
    <>
      <div className="flex min-h-8 items-center justify-between gap-4">
        <p role="status" className="text-body">
          {update.state === "available" ? `You have ${app.version}. Version ${update.version} is ready.` : `You have version ${app.version}. ${said[update.state] ?? ""}`}
        </p>
        <UpdateButton />
        {["unknown", "checking", "current"].includes(update.state) && (
          <Button disabled={update.state === "checking"} onClick={() => void attempt(api.checkForUpdates)}>
            Check now
          </Button>
        )}
      </div>
      {update.state === "available" && update.notes && <p className="selectable mt-3 max-w-prose whitespace-pre-wrap text-muted">{update.notes}</p>}
      <p className="mt-3 max-w-prose text-muted">
        Updating closes Sidekick for a moment. Your conversations and settings stay.{" "}
        <button type="button" className="rounded underline underline-offset-2 hover:text-ink" onClick={() => void attempt(() => api.openLink(RELEASES))}>
          See all versions
        </button>
      </p>
      <div className="mt-4 border-t border-line">
        <Toggle
          label="Check for updates"
          note="Asks GitHub every few hours whether there's a newer version. Nothing about you or your conversations is sent, and nothing is installed until you say so."
          checked={settings.checkForUpdates}
          onChange={(checkForUpdates) => void save({ checkForUpdates })}
        />
      </div>
    </>
  );
}

function Troubleshooting() {
  const { app, shortcut } = useStore((s) => s.snapshot!);
  const target = useStore((s) => s.target);
  useEffect(() => void refresh(), []);
  const facts: [string, string][] = [
    ["Version", app.version],
    ["Shortcut", shortcut.active ? `${shortcut.shortcut} is working` : (shortcut.problem ?? "Not working")],
    ["Model", target?.ready ? `${target.model?.label} is ready` : (target?.problem ?? "Checking")],
    ["Last launcher opening", app.lastOpenMs ? `${app.lastOpenMs} ms` : "Not opened yet"],
    ["Data", app.dataDir],
  ];
  return (
    <>
      <dl className="selectable divide-y divide-line">
        {facts.map(([k, v]) => (
          <div key={k} className="grid grid-cols-[11rem_1fr] py-2.5">
            <dt className="text-muted">{k}</dt>
            <dd className="[overflow-wrap:anywhere]">{v}</dd>
          </div>
        ))}
      </dl>
      <Heading note="Technical events from the last five days. They never contain your messages, file names or key.">Logs</Heading>
      <Button onClick={() => void attempt(api.openLogs)}>Open the log folder</Button>
    </>
  );
}

function About() {
  const app = useStore((s) => s.snapshot!.app);
  return (
    <div className="max-w-prose space-y-3 text-body">
      <p>
        {app.name} {app.version}. A desktop companion that reads what you give it, and asks before it acts.
      </p>
      <p className="text-muted">Models make mistakes, and text in files or web pages can mislead them. Check anything that matters.</p>
    </div>
  );
}
