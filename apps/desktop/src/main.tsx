import { getCurrentWindow } from "@tauri-apps/api/window";
import { Component, lazy, type ReactNode, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { Launcher } from "./launcher/Launcher";
import { start, useStore } from "./lib/store";
import { Button } from "./ui/controls";
import "./theme.css";

const MainWindow = lazy(() => import("./main/MainWindow").then((m) => ({ default: m.MainWindow })));

function Broken({ text }: { text: string }) {
  return (
    <div role="alert" className="flex h-screen flex-col items-start justify-center gap-3 p-8">
      <h1 className="text-title font-semibold">This window ran into a problem</h1>
      <p className="selectable max-w-prose text-muted">{text} Your conversations are safe on this PC.</p>
      <Button onClick={() => location.reload()}>Reload the window</Button>
    </div>
  );
}

class Boundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  override render() {
    return this.state.failed ? <Broken text="Something unexpected happened." /> : this.props.children;
  }
}

function App({ label }: { label: string }) {
  const ready = useStore((s) => s.snapshot !== null);
  const failed = useStore((s) => s.failedToStart);
  const still = useStore((s) => s.snapshot?.settings.reduceMotion ?? false);
  if (failed) return <Broken text={failed.message} />;
  if (!ready) return null;
  document.documentElement.toggleAttribute("data-reduce-motion", still);
  return label === "launcher" ? <Launcher /> : <MainWindow />;
}

// The page is an app, not a document: no browser menu except where text can be edited or copied.
window.addEventListener("contextmenu", (e) => {
  const t = e.target as Element;
  if (!t.closest("input, textarea") && getSelection()?.isCollapsed !== false) e.preventDefault();
});

void start();
createRoot(document.getElementById("root")!).render(
  <Boundary>
    <Suspense>
      <App label={getCurrentWindow().label} />
    </Suspense>
  </Boundary>,
);
