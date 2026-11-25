import { useRef } from "react";
import { useI18n } from "@/lib/i18n";
import { cn } from "@/lib/utils";

/**
 * Vertical drag handle between the list and the details panel.
 * Uses pointer capture so the drag keeps working outside the handle.
 */
export function SplitHandle({
  container,
  width,
  onChange,
  onCommit,
}: {
  container: React.RefObject<HTMLElement | null>;
  width: number;
  onChange: (width: number) => void;
  onCommit: () => void;
}) {
  const dragging = useRef(false);
  const { t } = useI18n();

  const update = (clientX: number) => {
    const element = container.current;
    if (!element) return;
    const rect = element.getBoundingClientRect();
    if (rect.width === 0) return;
    const rtl = getComputedStyle(element).direction === "rtl";
    const pct = rtl
      ? ((clientX - rect.left) / rect.width) * 100
      : ((rect.right - clientX) / rect.width) * 100;
    onChange(pct);
  };

  const stop = () => {
    if (!dragging.current) return;
    dragging.current = false;
    document.body.style.cursor = "";
    document.body.style.userSelect = "";
    onCommit();
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t("layout.resize")}
      aria-valuenow={width}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault();
        dragging.current = true;
        e.currentTarget.setPointerCapture(e.pointerId);
        document.body.style.cursor = "col-resize";
        document.body.style.userSelect = "none";
      }}
      onPointerMove={(e) => {
        if (dragging.current) update(e.clientX);
      }}
      onPointerUp={stop}
      onPointerCancel={stop}
      onDoubleClick={() => {
        onChange(46);
        onCommit();
      }}
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          onChange(width + 2);
          onCommit();
        } else if (e.key === "ArrowRight") {
          e.preventDefault();
          onChange(width - 2);
          onCommit();
        }
      }}
      className={cn(
        "group relative hidden w-1.5 shrink-0 cursor-col-resize touch-none items-center justify-center md:flex",
      )}
      title={t("layout.resize")}
    >
      <span className="h-full w-px bg-border transition-colors group-hover:bg-primary/50" />
    </div>
  );
}

/** Drag handle at the sidebar's outer edge; width is stored in pixels. */
export function SidebarHandle({
  width,
  onChange,
  onCommit,
}: {
  width: number;
  onChange: (width: number) => void;
  onCommit: () => void;
}) {
  const start = useRef<{ x: number; width: number; rtl: boolean } | null>(null);
  const { t } = useI18n();

  const clamp = (value: number) => Math.min(360, Math.max(200, Math.round(value)));
  const rtl = () =>
    typeof document !== "undefined" &&
    getComputedStyle(document.documentElement).direction === "rtl";

  const stop = () => {
    if (!start.current) return;
    start.current = null;
    document.body.style.cursor = "";
    document.body.style.userSelect = "";
    onCommit();
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t("layout.resize")}
      aria-valuenow={width}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        start.current = { x: e.clientX, width, rtl: rtl() };
        document.body.style.cursor = "col-resize";
        document.body.style.userSelect = "none";
      }}
      onPointerMove={(e) => {
        const s = start.current;
        if (!s) return;
        const delta = s.rtl ? s.x - e.clientX : e.clientX - s.x;
        onChange(clamp(s.width + delta));
      }}
      onPointerUp={stop}
      onPointerCancel={stop}
      onDoubleClick={() => {
        onChange(240);
        onCommit();
      }}
      onKeyDown={(e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        e.preventDefault();
        const step = e.key === "ArrowRight" ? 8 : -8;
        onChange(clamp(width + (rtl() ? -step : step)));
        onCommit();
      }}
      className="group hidden w-1.5 shrink-0 cursor-col-resize touch-none items-center justify-center md:flex"
      title={t("layout.resize")}
    >
      <span className="h-full w-px bg-transparent transition-colors group-hover:bg-primary/50" />
    </div>
  );
}
