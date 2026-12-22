// What Settings → Billing says about the plan, from the engine's licence view
// (`license_state`) and, when the build has it, `plan_state` (#67). Prices
// never appear here: they stay off the app until just before launch.

const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/**
 * `{title, detail, paid}` for the plan badge and the line beside it, or null
 * while nothing has loaded.
 * @param {{active: boolean, expires_at?: string}|null} license
 * @param {{paid?: boolean, trial?: {active: boolean, days_left: number}|null, cap?: number|null, used?: number|null}|null} plan
 */
export function planLines(license, plan) {
  if (!license && !plan) return null;
  if (license?.active || plan?.paid) {
    const until = license?.expires_at ? `Active until ${license.expires_at.slice(0, 10)}.` : "Active.";
    return { title: "Paid plan", detail: `${until} Unlimited clips and cloud backup.`, paid: true };
  }
  if (plan?.trial?.active) {
    return { title: "Free month", detail: `Unlimited clips for ${plural(plan.trial.days_left, "more day", "more days")}, then ${plan.cap ?? 30} a month.`, paid: false };
  }
  if (plan && typeof plan.cap === "number") {
    const left = Math.max(0, plan.cap - (plan.used ?? 0));
    return { title: "Free plan", detail: `${plural(left, "clip", "clips")} left this month, of ${plan.cap}.`, paid: false };
  }
  return { title: "Free plan", detail: "", paid: false };
}
