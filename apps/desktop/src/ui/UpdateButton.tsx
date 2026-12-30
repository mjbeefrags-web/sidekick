import { Download } from "lucide-react";
import { api } from "../lib/ipc";
import { attempt, useStore } from "../lib/store";
import { Button } from "./controls";

/** Appears only when there's a newer version. Nothing is downloaded until it's pressed. */
export function UpdateButton({ className }: { className?: string }) {
  const update = useStore((s) => s.snapshot!.update);
  if (update.state === "available") {
    return (
      <Button look="primary" className={className} title="Downloads it, then closes Sidekick and opens the new version" onClick={() => void attempt(api.installUpdate)}>
        <Download aria-hidden className="size-4" />
        Update to {update.version}
      </Button>
    );
  }
  const progress =
    update.state === "installing"
      ? "Installing. Sidekick will open again"
      : update.state === "downloading"
        ? `Downloading the update${update.percent === null ? "" : `, ${update.percent}%`}`
        : null;
  return (
    progress && (
      <p role="status" className={`text-muted ${className ?? ""}`}>
        {progress}
      </p>
    )
  );
}
