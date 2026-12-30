import { Check, Copy } from "lucide-react";
import { type ReactNode, memo, useEffect, useRef, useState } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import rehypeHighlight from "rehype-highlight";
import remarkGfm from "remark-gfm";
import { api } from "../lib/ipc";
import { attempt } from "../lib/store";
import { Button, Dialog, IconButton } from "../ui/controls";

export function CopyButton({ text, label }: { text: string | (() => string); label: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1600);
    return () => clearTimeout(t);
  }, [copied]);
  return (
    <IconButton
      label={copied ? "Copied" : label}
      onClick={async () => setCopied(await attempt(() => api.copy(typeof text === "function" ? text() : text)))}
    >
      {copied ? <Check /> : <Copy />}
    </IconButton>
  );
}

function CodeBlock({ children }: { children: ReactNode }) {
  const ref = useRef<HTMLPreElement>(null);
  const child = (Array.isArray(children) ? children[0] : children) as { props?: { className?: string } } | undefined;
  const language = /language-([\w+#-]+)/.exec(child?.props?.className ?? "")?.[1];
  return (
    <div className="overflow-hidden rounded-lg border border-line bg-raised" dir="ltr">
      <div className="flex h-9 items-center justify-between border-b border-line pr-1 pl-3 text-note text-muted">
        <span>{language ?? "Text"}</span>
        <CopyButton label="Copy code" text={() => ref.current?.textContent?.replace(/\n$/, "") ?? ""} />
      </div>
      <pre ref={ref} tabIndex={0} aria-label={`${language ?? "Text"} code`} className="overflow-x-auto p-3 font-mono text-[0.8125rem] leading-relaxed">
        {children}
      </pre>
    </div>
  );
}

/** Models can write any link, so the real address is shown before it opens. */
function Link({ href, children }: { href?: string | undefined; children?: ReactNode }) {
  const [asking, setAsking] = useState(false);
  if (!href || !/^https?:\/\//i.test(href)) return <span>{children}</span>;
  return (
    <>
      <button type="button" className="text-start underline decoration-line-strong underline-offset-2 hover:decoration-ink" onClick={() => setAsking(true)}>
        {children}
      </button>
      {asking && (
        <Dialog
          title="Open this link in your browser?"
          onClose={() => setAsking(false)}
          footer={
            <>
              <Button onClick={() => setAsking(false)}>Cancel</Button>
              <Button
                look="primary"
                autoFocus
                onClick={() => {
                  setAsking(false);
                  void attempt(() => api.openLink(href));
                }}
              >
                Open link
              </Button>
            </>
          }
        >
          <p className="selectable rounded-md border border-line bg-raised p-3 font-mono text-note break-all">{href}</p>
        </Dialog>
      )}
    </>
  );
}

const components: Components = {
  pre: ({ children }) => <CodeBlock>{children}</CodeBlock>,
  a: ({ href, children }) => <Link href={href}>{children}</Link>,
  // Loading a picture would tell its server that this conversation exists, and could carry text
  // out in the address.
  img: ({ alt }) => <span className="text-muted">[Picture not loaded{alt ? `: ${alt}` : ""}]</span>,
  table: ({ children }) => (
    <div className="overflow-x-auto" tabIndex={0} role="group" aria-label="Table">
      <table>{children}</table>
    </div>
  ),
  p: ({ children }) => <p dir="auto">{children}</p>,
  li: ({ children }) => <li dir="auto">{children}</li>,
  h1: ({ children }) => <h3 dir="auto">{children}</h3>,
  h2: ({ children }) => <h3 dir="auto">{children}</h3>,
  h3: ({ children }) => <h4 dir="auto">{children}</h4>,
  input: ({ checked }) => <input type="checkbox" checked={!!checked} readOnly disabled className="mr-1.5" />,
};

const remark = [remarkGfm];
const highlight = [rehypeHighlight];

/** Raw HTML in a reply is shown as text, never as markup. */
export const Markdown = memo(function Markdown({ text, done }: { text: string; done: boolean }) {
  return (
    <div className="prose selectable">
      {/* Colouring code on every new word is slow, so it waits for the end. */}
      <ReactMarkdown remarkPlugins={remark} rehypePlugins={done ? highlight : null} components={components}>
        {text}
      </ReactMarkdown>
    </div>
  );
});
