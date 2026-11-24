import { useEffect, memo } from "react";
import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useStore, type Toast } from "@/lib/store";
import { cn } from "@/lib/utils";

function ToastItem({ toast }: { toast: Toast }) {
  const remove = useStore((s) => s.removeToast);

  useEffect(() => {
    const timer = window.setTimeout(() => remove(toast.id), toast.kind === "error" ? 8000 : 4500);
    return () => window.clearTimeout(timer);
  }, [toast.id, toast.kind, remove]);

  const Icon = toast.kind === "error" ? AlertTriangle : toast.kind === "success" ? CheckCircle2 : Info;

  return (
    <div
      className={cn(
        "pointer-events-auto flex w-80 animate-fade-in items-start gap-2 rounded-lg border bg-card px-3 py-2 shadow-xl shadow-black/40",
        toast.kind === "error"
          ? "border-destructive/30"
          : toast.kind === "success"
            ? "border-success/30"
            : "border-border",
      )}
    >
      <Icon
        className={cn(
          "mt-0.5 size-3.5 shrink-0",
          toast.kind === "error"
            ? "text-destructive"
            : toast.kind === "success"
              ? "text-success"
              : "text-primary",
        )}
      />
      <p className="min-w-0 flex-1 break-words text-[11.5px] leading-relaxed text-foreground/90">
        {toast.text}
      </p>
      <button
        className="rounded p-0.5 text-muted-foreground hover:text-foreground"
        onClick={() => remove(toast.id)}
      >
        <X className="size-3" />
      </button>
    </div>
  );
}

function ToastsBase() {
  const toasts = useStore((s) => s.toasts);
  return (
    <div className="pointer-events-none fixed bottom-3 end-3 z-[60] flex flex-col gap-2">
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} />
      ))}
    </div>
  );
}

export const Toasts = memo(ToastsBase);
