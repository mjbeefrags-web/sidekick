import { useState } from "react";
import { shortcutFrom } from "../lib/format";
import { api, asProblem } from "../lib/ipc";
import { refresh, useStore } from "../lib/store";
import { Button, Keys } from "../ui/controls";

const suggestions = ["Alt+Shift+Space", "Ctrl+Alt+Shift+Space", "Ctrl+Shift+Space"];

/** Records a new shortcut and tries it right away. If another app has it, the old one stays. */
export function ShortcutField() {
  const status = useStore((s) => s.snapshot!.shortcut);
  const [recording, setRecording] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const use = async (shortcut: string) => {
    setRecording(false);
    try {
      await api.setShortcut(shortcut);
      setProblem(null);
      await refresh();
    } catch (e) {
      setProblem(asProblem(e).message);
    }
  };
  const shown = problem ?? status.problem;

  return (
    <div>
      <div className="flex items-center gap-3">
        <button
          type="button"
          aria-label={recording ? "Press the new shortcut. Escape cancels" : `Shortcut: ${status.shortcut}. Press to change`}
          onClick={() => setRecording(true)}
          onBlur={() => setRecording(false)}
          onKeyDown={(e) => {
            if (!recording || e.key === "Tab") return;
            e.preventDefault();
            e.stopPropagation();
            if (e.key === "Escape") setRecording(false);
            else {
              const s = shortcutFrom(e.nativeEvent);
              if (s) void use(s);
            }
          }}
          className="flex h-10 min-w-56 items-center justify-center rounded-md border border-line-strong bg-raised px-4"
        >
          {recording ? <span className="text-muted">Press the new keys</span> : <Keys shortcut={status.shortcut} />}
        </button>
        {!recording && <Button onClick={(e) => (e.currentTarget.previousElementSibling as HTMLElement).click()}>Change</Button>}
      </div>
      {shown && (
        <div role="alert" className="mt-2 text-danger">
          {shown}
          <span className="mt-2 flex flex-wrap items-center gap-2 text-ink">
            {suggestions
              .filter((s) => s !== status.shortcut)
              .map((s) => (
                <Button key={s} onClick={() => void use(s)}>
                  Use <Keys shortcut={s} />
                </Button>
              ))}
          </span>
        </div>
      )}
    </div>
  );
}
