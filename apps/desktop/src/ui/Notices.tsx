import { X } from "lucide-react";
import { dismiss, useStore } from "../lib/store";
import { cx, IconButton } from "./controls";

export function Notices() {
  const notices = useStore((s) => s.notices);
  return (
    <div role="status" aria-live="polite" className="pointer-events-none fixed inset-x-0 bottom-16 z-20 flex flex-col items-center gap-2 px-4">
      {notices.map((n) => (
        <div key={n.id} className={cx("pointer-events-auto flex max-w-lg items-center gap-2 rounded-md border bg-raised py-1 pr-1 pl-3 shadow-lg", n.bad ? "border-danger" : "border-line")}>
          <p className="selectable py-1">{n.text}</p>
          <IconButton label="Dismiss" onClick={() => dismiss(n.id)}>
            <X />
          </IconButton>
        </div>
      ))}
    </div>
  );
}
