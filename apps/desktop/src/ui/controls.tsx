import { type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode, type Ref, useEffect, useId, useRef } from "react";
import { X } from "lucide-react";
import { shortcutKeys } from "../lib/format";

export const cx = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(" ");

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  look?: "primary" | "plain" | "quiet" | "danger";
  ref?: Ref<HTMLButtonElement>;
};

const looks = {
  primary: "bg-ink text-surface hover:opacity-90",
  plain: "border border-line bg-raised hover:bg-hover",
  quiet: "text-muted hover:bg-hover hover:text-ink",
  danger: "bg-danger-fill text-white hover:opacity-90",
};

export function Button({ look = "plain", className, type = "button", ...rest }: ButtonProps) {
  return (
    <button
      type={type}
      className={cx(
        "inline-flex h-8 shrink-0 items-center justify-center gap-1.5 rounded-md px-3 text-ui font-medium transition-colors duration-100",
        looks[look],
        className,
      )}
      {...rest}
    />
  );
}

/** An icon-only button. `label` is its accessible name and tooltip. */
export function IconButton({ label, className, type = "button", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button
      type={type}
      aria-label={label}
      title={label}
      className={cx(
        "inline-flex size-8 shrink-0 items-center justify-center rounded-md text-muted transition-colors duration-100 hover:bg-hover hover:text-ink [&_svg]:size-4",
        className,
      )}
      {...rest}
    />
  );
}

/** Shortcuts that work wherever the focus is. Open menus and dialogs keep their keys to themselves. */
export function useWindowKeys(onKey: (e: KeyboardEvent) => void) {
  const latest = useRef(onKey);
  latest.current = onKey;
  useEffect(() => {
    const run = (e: KeyboardEvent) => !e.isComposing && !e.defaultPrevented && latest.current(e);
    window.addEventListener("keydown", run);
    return () => window.removeEventListener("keydown", run);
  }, []);
}

export function Keys({ shortcut }: { shortcut: string }) {
  return (
    <span className="inline-flex gap-1 text-note text-muted">
      {shortcutKeys(shortcut).map((k) => (
        <kbd key={k} className="rounded border border-line bg-raised px-1.5 font-sans">
          {k}
        </kbd>
      ))}
    </span>
  );
}

export function TextInput({ label, note, error, className, ...rest }: InputHTMLAttributes<HTMLInputElement> & { label: string; note?: ReactNode; error?: string | null }) {
  const id = useId();
  return (
    <div className={className}>
      <label htmlFor={id} className="mb-1 block font-medium">
        {label}
      </label>
      <input
        id={id}
        aria-invalid={!!error}
        aria-describedby={error || note ? `${id}-note` : undefined}
        spellCheck={false}
        className="h-9 w-full rounded-md border border-line-strong bg-raised px-2.5"
        {...rest}
      />
      {(error || note) && (
        <p id={`${id}-note`} className={cx("mt-1 text-note", error ? "text-danger" : "text-muted")}>
          {error || note}
        </p>
      )}
    </div>
  );
}

export function Toggle({ label, note, checked, onChange, disabled }: { label: string; note?: ReactNode; checked: boolean; onChange: (on: boolean) => void; disabled?: boolean }) {
  const id = useId();
  return (
    <div className="flex items-start justify-between gap-6 py-3">
      <div>
        <label htmlFor={id} className="font-medium">
          {label}
        </label>
        {note && (
          <p id={`${id}-note`} className="mt-0.5 max-w-prose text-note text-muted">
            {note}
          </p>
        )}
      </div>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        aria-describedby={note ? `${id}-note` : undefined}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cx("relative h-5 w-9 shrink-0 rounded-full border transition-colors", checked ? "border-ink bg-ink" : "border-line-strong bg-raised")}
      >
        <span className={cx("absolute top-[3px] left-[3px] size-3 rounded-full transition-transform", checked ? "translate-x-4 bg-surface" : "bg-line-strong")} />
      </button>
    </div>
  );
}

/** One choice from a few, all visible. Arrow keys move between them, as with any radio group. */
export function Choice<T extends string>({ label, value, options, onChange, hideLabel }: { label: string; value: T; options: { value: T; label: string; title?: string }[]; onChange: (v: T) => void; hideLabel?: boolean }) {
  const name = useId();
  return (
    <fieldset className="flex shrink-0 items-center gap-3">
      <legend className={hideLabel ? "sr-only" : "float-left font-medium"}>{label}</legend>
      <div className="flex shrink-0 rounded-md border border-line bg-raised p-0.5 whitespace-nowrap">
        {options.map((o) => (
          <label
            key={o.value}
            title={o.title}
            className={cx(
              "rounded-[4px] px-2.5 py-1 text-ui leading-tight has-focus-visible:outline-2 has-focus-visible:outline-ink",
              o.value === value ? "bg-hover font-medium text-ink" : "text-muted hover:text-ink",
            )}
          >
            <input type="radio" name={name} value={o.value} checked={o.value === value} onChange={() => onChange(o.value)} className="sr-only" />
            {o.label}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** A native dialog: the page behind is inert, Escape closes it and focus returns by itself. */
export function Dialog({ title, onClose, children, footer, wide }: { title: string; onClose: () => void; children: ReactNode; footer?: ReactNode; wide?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const d = ref.current;
    const before = document.activeElement;
    d?.showModal();
    return () => {
      d?.close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={ref}
      aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onKeyDown={(e) => e.stopPropagation()}
      onMouseDown={(e) => e.target === ref.current && onClose()}
      className={cx("max-h-[85vh] w-[calc(100vw-3rem)] flex-col rounded-lg border border-line bg-surface text-ink open:flex", wide ? "max-w-2xl" : "max-w-md")}
    >
      <header className="flex items-center justify-between gap-4 py-3 pr-3 pl-5">
        <h2 id={id} className="text-body font-semibold">
          {title}
        </h2>
        <IconButton label="Close" onClick={onClose}>
          <X />
        </IconButton>
      </header>
      <div className="min-h-0 overflow-y-auto px-5 pb-5">{children}</div>
      {footer && <footer className="flex justify-end gap-2 border-t border-line px-5 py-3">{footer}</footer>}
    </dialog>
  );
}

export function Confirm({ title, children, action, onConfirm, onClose }: { title: string; children: ReactNode; action: string; onConfirm: () => void; onClose: () => void }) {
  return (
    <Dialog
      title={title}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose} autoFocus>
            Cancel
          </Button>
          <Button
            look="danger"
            onClick={() => {
              onConfirm();
              onClose();
            }}
          >
            {action}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  );
}
