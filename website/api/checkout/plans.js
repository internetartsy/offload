// What can be bought. Amounts are in the smallest currency unit (cents,
// paise). USD prices match the website's pricing section; INR prices come
// from the Worker's settings so they can be set without a code change, and a
// plan isn't offered in INR until its price is set.

export const PLANS = {
  "3m": { name: "Offload · 3 months", months: 3, usd: 900, inrSetting: "PRICE_INR_3M" },
  "1y": { name: "Offload · 1 year", months: 12, usd: 2900, inrSetting: "PRICE_INR_1Y" },
};

export const CURRENCIES = ["usd", "inr"];

/** The price of `plan` in `currency`, or null when it isn't on sale in it. */
export function priceOf(planId, currency, env = {}) {
  const plan = PLANS[planId];
  if (!plan || !CURRENCIES.includes(currency)) return null;
  if (currency === "usd") return plan.usd;
  const inr = Number(env[plan.inrSetting]);
  return Number.isInteger(inr) && inr > 0 ? inr : null;
}

/** `months` after `from` (a Date), keeping the day where the month allows. */
export function addMonths(from, months) {
  const d = new Date(from);
  const day = d.getUTCDate();
  d.setUTCDate(1);
  d.setUTCMonth(d.getUTCMonth() + months);
  const last = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 0)).getUTCDate();
  d.setUTCDate(Math.min(day, last));
  return d;
}
