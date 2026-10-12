import { Bluetooth, Card as CardIcon, Check, Cross, Download, Wifi } from "./icons.jsx";
import { Spinner, cx } from "./ui.jsx";

const ICONS = { pair: Bluetooth, wifi: Wifi, list: CardIcon, copy: Download };

export default function Stepper({ steps }) {
  return (
    <ol className="relative">
      {steps.map((step, i) => {
        const Icon = ICONS[step.key] || Check;
        const last = i === steps.length - 1;
        return (
          <li key={step.key} className="relative flex gap-3 pb-5 last:pb-0">
            {!last && (
              <span
                className={cx(
                  "absolute left-[13px] top-8 bottom-1 w-px",
                  step.status === "done" ? "bg-neutral-900 dark:bg-neutral-200" : "bg-neutral-200 dark:bg-neutral-800",
                )}
              />
            )}
            <span
              className={cx(
                "relative z-10 flex h-7 w-7 shrink-0 items-center justify-center rounded-full border transition-colors",
                step.status === "done" && "border-neutral-900 bg-neutral-900 text-white dark:border-white dark:bg-white dark:text-neutral-900",
                step.status === "active" && "border-neutral-900 bg-white text-neutral-900 dark:border-white dark:bg-neutral-900 dark:text-white",
                step.status === "error" && "border-red-300 bg-red-50 text-red-600 dark:border-red-500/40 dark:bg-red-500/10 dark:text-red-400",
                step.status === "pending" && "border-neutral-200 bg-white text-neutral-400 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-600",
              )}
            >
              {step.status === "done" ? (
                <Check className="h-3.5 w-3.5" />
              ) : step.status === "error" ? (
                <Cross className="h-3.5 w-3.5" />
              ) : step.status === "active" ? (
                <Spinner className="h-3.5 w-3.5" />
              ) : (
                <Icon className="h-3.5 w-3.5" />
              )}
            </span>
            <div className="min-w-0 pt-[3px]">
              <div
                className={cx(
                  "text-sm font-medium",
                  step.status === "pending" && "text-neutral-400 dark:text-neutral-600",
                )}
              >
                {step.label}
              </div>
              {step.detail && (
                <div
                  className={cx(
                    "mt-0.5 break-words text-[13px] leading-snug",
                    step.status === "error" ? "text-red-600 dark:text-red-400" : "text-neutral-500 dark:text-neutral-400",
                  )}
                >
                  {step.detail}
                </div>
              )}
            </div>
          </li>
        );
      })}
    </ol>
  );
}
