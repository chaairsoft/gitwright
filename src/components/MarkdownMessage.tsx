import { memo } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkBreaks from "remark-breaks";
import remarkGfm from "remark-gfm";
import { openUrl } from "@tauri-apps/plugin-opener";
import { cn } from "@/lib/utils";

/** Only web links leave the app; everything else stays inert text. */
function safeHref(href: string | undefined): string | null {
  if (!href) return null;
  return /^https?:\/\//i.test(href) ? href : null;
}

const components: Components = {
  h1: ({ children }) => (
    <h1 className="mt-2.5 mb-1 text-[13.5px] font-semibold first:mt-0">{children}</h1>
  ),
  h2: ({ children }) => (
    <h2 className="mt-2.5 mb-1 text-[13px] font-semibold first:mt-0">{children}</h2>
  ),
  h3: ({ children }) => (
    <h3 className="mt-2 mb-1 text-[12.5px] font-semibold first:mt-0">{children}</h3>
  ),
  h4: ({ children }) => (
    <h4 className="mt-2 mb-1 text-[12px] font-semibold first:mt-0">{children}</h4>
  ),
  h5: ({ children }) => (
    <h5 className="mt-2 mb-1 text-[12px] font-semibold first:mt-0">{children}</h5>
  ),
  h6: ({ children }) => (
    <h6 className="mt-2 mb-1 text-[12px] font-semibold first:mt-0">{children}</h6>
  ),
  p: ({ children }) => <p className="mt-1.5 leading-relaxed first:mt-0 last:mb-0">{children}</p>,
  strong: ({ children }) => <strong className="font-semibold text-foreground">{children}</strong>,
  em: ({ children }) => <em className="italic">{children}</em>,
  del: ({ children }) => <del className="line-through opacity-80">{children}</del>,
  ul: ({ children }) => (
    <ul className="mt-1.5 list-disc space-y-0.5 ps-4 first:mt-0">{children}</ul>
  ),
  ol: ({ children }) => (
    <ol className="mt-1.5 list-decimal space-y-0.5 ps-4 first:mt-0">{children}</ol>
  ),
  li: ({ children }) => <li className="leading-relaxed">{children}</li>,
  blockquote: ({ children }) => (
    <blockquote className="mt-1.5 border-s-2 border-primary/40 ps-2 text-muted-foreground first:mt-0">
      {children}
    </blockquote>
  ),
  hr: () => <hr className="my-2 border-border" />,
  a: ({ href, children }) => {
    const safe = safeHref(href);
    if (!safe) return <span>{children}</span>;
    return (
      <a
        href={safe}
        onClick={(event) => {
          event.preventDefault();
          void openUrl(safe);
        }}
        className="text-primary underline decoration-primary/40 underline-offset-2 hover:decoration-primary"
      >
        {children}
      </a>
    );
  },
  code: ({ className, children }) => (
    <code
      className={cn(
        "rounded bg-muted/70 px-1 py-0.5 font-mono text-[10.5px] text-foreground/90",
        className,
      )}
    >
      {children}
    </code>
  ),
  pre: ({ children }) => (
    <pre
      dir="ltr"
      className="mt-1.5 max-w-full overflow-x-auto rounded-md border border-border bg-background/60 p-2 font-mono text-[10.5px] leading-relaxed first:mt-0 [&>code]:bg-transparent [&>code]:p-0"
    >
      {children}
    </pre>
  ),
  table: ({ children }) => (
    <div className="my-1.5 max-w-full overflow-x-auto first:mt-0">
      <table className="w-full border-collapse text-[11px]">{children}</table>
    </div>
  ),
  th: ({ children }) => (
    <th className="border border-border bg-muted/50 px-1.5 py-1 text-start font-semibold">
      {children}
    </th>
  ),
  td: ({ children }) => (
    <td className="border border-border px-1.5 py-1 align-top">{children}</td>
  ),
  input: ({ checked }) => (
    <input
      type="checkbox"
      checked={Boolean(checked)}
      disabled
      className="me-1 size-3 align-middle accent-primary"
    />
  ),
  img: ({ alt }) => <span className="text-muted-foreground">[{alt || "image"}]</span>,
};

/**
 * Renders model answers as Markdown. Raw HTML is never enabled, links are
 * opened through the OS browser, and remote images stay as text so a reply
 * cannot trigger a hidden request.
 */
export const MarkdownMessage = memo(function MarkdownMessage({
  text,
  className,
}: {
  text: string;
  className?: string;
}) {
  return (
    <div
      dir="auto"
      className={cn("min-w-0 break-words text-[12px] leading-relaxed", className)}
    >
      <Markdown remarkPlugins={[remarkGfm, remarkBreaks]} components={components}>
        {text}
      </Markdown>
    </div>
  );
});

