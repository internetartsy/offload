import { useState } from "react";

export function cx(...parts) {
  return parts.filter(Boolean).join(" ");
}

const buttonVariants = {
  primary:
    "bg-neutral-900 text-white hover:bg-neutral-800 dark:bg-white dark:text-neutral-900 dark:hover:bg-neutral-200",
  secondary:
    "border border-neutral-200 bg-white text-neutral-900 hover:bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-100 dark:hover:bg-neutral-800",
  ghost: "text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100",
  danger: "border border-red-200 bg-white text-red-700 hover:bg-red-50 dark:border-red-900/60 dark:bg-transparent dark:text-red-400 dark:hover:bg-red-950/40",
};

const buttonSizes = {
  sm: "h-8 px-3 text-[13px] gap-1.5",
  md: "h-9 px-3.5 text-sm gap-2",
  lg: "h-11 px-5 text-[15px] gap-2",
};

export function Button({ variant = "primary", size = "md", loading = false, className, children, ...props }) {
  return (
    <button
      className={cx(
        "relative inline-flex select-none items-center justify-center rounded-lg font-medium transition-colors",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-400 focus-visible:ring-offset-2 dark:focus-visible:ring-offset-neutral-950",
        "disabled:pointer-events-none disabled:opacity-50",
        buttonVariants[variant],
        buttonSizes[size],
        className,
      )}
      disabled={loading || props.disabled}
      {...props}
    >
      {/* Keeps its width while loading: the label stays, invisibly. */}
      <span className={cx("inline-flex items-center gap-2", loading && "invisible")}>{children}</span>
      {loading && (
        <span className="absolute inset-0 flex items-center justify-center">
          <Spinner className="h-4 w-4" />
        </span>
      )}
    </button>
  );
}

export function Spinner({ className }) {
  return (
    <svg className={cx("animate-spin", className)} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <circle cx="12" cy="12" r="9" stroke="currentColor" strokeOpacity="0.2" strokeWidth="3" />
      <path d="M21 12a9 9 0 0 0-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
    </svg>
  );
}

const badgeTones = {
  neutral: "bg-neutral-100 text-neutral-700 dark:bg-neutral-800 dark:text-neutral-300",
  green: "bg-emerald-50 text-emerald-700 ring-emerald-600/15 dark:bg-emerald-500/10 dark:text-emerald-400",
  amber: "bg-amber-50 text-amber-800 ring-amber-600/20 dark:bg-amber-500/10 dark:text-amber-300",
  red: "bg-red-50 text-red-700 ring-red-600/15 dark:bg-red-500/10 dark:text-red-400",
  blue: "bg-sky-50 text-sky-700 ring-sky-600/15 dark:bg-sky-500/10 dark:text-sky-300",
};

export function Badge({ tone = "neutral", className, children }) {
  return (
    <span
      className={cx(
        "inline-flex items-center gap-1 whitespace-nowrap rounded-md px-1.5 py-0.5 text-[11px] font-medium ring-1 ring-inset ring-transparent",
        badgeTones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function Card({ className, children, ...props }) {
  return (
    <div
      className={cx(
        "rounded-xl border border-neutral-200 bg-white shadow-[0_1px_2px_rgba(0,0,0,0.04)] dark:border-neutral-800 dark:bg-neutral-900",
        className,
      )}
      {...props}
    >
      {children}
    </div>
  );
}

export function Progress({ value, className, tone = "neutral" }) {
  const pct = Math.max(0, Math.min(100, value || 0));
  return (
    <div
      className={cx("h-1.5 w-full overflow-hidden rounded-full bg-neutral-100 dark:bg-neutral-800", className)}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(pct)}
    >
      <div
        className={cx(
          "h-full rounded-full transition-[width] duration-500 ease-out",
          tone === "green" ? "bg-emerald-500" : tone === "red" ? "bg-red-500" : "bg-neutral-900 dark:bg-white",
        )}
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

export function CopyField({ label, value, secret = false }) {
  const [copied, setCopied] = useState(false);
  const [revealed, setRevealed] = useState(!secret);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      setRevealed(true);
    }
  };
  return (
    <div>
      <div className="mb-1 text-[12px] font-medium text-neutral-500 dark:text-neutral-400">{label}</div>
      <div className="flex items-center gap-1.5 rounded-lg border border-neutral-200 bg-neutral-50 py-1 pl-3 pr-1 dark:border-neutral-800 dark:bg-neutral-950">
        <code className="min-w-0 flex-1 truncate font-mono text-[13px]">
          {revealed ? value : "•".repeat(Math.min(12, value.length))}
        </code>
        {secret && (
          <Button variant="ghost" size="sm" onClick={() => setRevealed((r) => !r)} aria-label={revealed ? "Hide" : "Show"}>
            {revealed ? "Hide" : "Show"}
          </Button>
        )}
        <Button variant="secondary" size="sm" onClick={copy}>
          {copied ? "Copied" : "Copy"}
        </Button>
      </div>
    </div>
  );
}

export function SignalBars({ level }) {
  return (
    <span className="inline-flex items-end gap-[2px]" aria-label={`Signal ${level} of 4`}>
      {[1, 2, 3, 4].map((n) => (
        <span
          key={n}
          className={cx(
            "w-[3px] rounded-sm",
            n <= level ? "bg-neutral-800 dark:bg-neutral-200" : "bg-neutral-200 dark:bg-neutral-700",
          )}
          style={{ height: 3 + n * 2.5 }}
        />
      ))}
    </span>
  );
}
