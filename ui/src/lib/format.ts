import type { Material } from "./api";

const inr = new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR", maximumFractionDigits: 2 });
const inr0 = new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR", maximumFractionDigits: 0 });
const num = new Intl.NumberFormat("en-IN");

/** Rupees. Whole rupees from ₹10,000 up, paise below. */
export const money = (v: number) => (Math.abs(v) >= 10000 ? inr0 : inr).format(v);
export const rate = (v: number) => `₹${v.toFixed(v % 1 ? 2 : 0)}/g`;

export const cm3 = (mm3: number) => `${(mm3 / 1000).toFixed(2)} cm³`;
export const cm2 = (mm2: number) => `${(mm2 / 100).toFixed(1)} cm²`;
export const grams = (g: number) => (g >= 1000 ? `${(g / 1000).toFixed(2)} kg` : `${g.toFixed(g < 10 ? 2 : 1)} g`);
/** 4321 s → "1 h 12 m"; under an hour → "45 m"; under a minute → "40 s". */
export function duration(s: number): string {
  if (!Number.isFinite(s) || s <= 0) return "—";
  if (s < 60) return `${Math.round(s)} s`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m} m`;
  const h = Math.floor(m / 60);
  return m % 60 ? `${h} h ${m % 60} m` : `${h} h`;
}
export const int = (n: number) => num.format(n);
export const dims = (v: number[]) => v.map((x) => x.toFixed(1)).join(" × ") + " mm";

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

const rtf = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
export function ago(ms: number): string {
  const s = (ms - Date.now()) / 1000;
  const abs = Math.abs(s);
  if (abs < 45) return "just now";
  if (abs < 3600) return rtf.format(Math.round(s / 60), "minute");
  if (abs < 86400) return rtf.format(Math.round(s / 3600), "hour");
  if (abs < 86400 * 30) return rtf.format(Math.round(s / 86400), "day");
  return new Date(ms).toLocaleDateString("en-IN", { day: "numeric", month: "short", year: "numeric" });
}

export const costPerGram = (m: Material) => (m.spoolWeightG > 0 ? m.spoolPrice / m.spoolWeightG : 0);

/** Case-insensitive match of every whitespace-separated token. */
export function matches(haystack: string, query: string): boolean {
  const h = haystack.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((t) => h.includes(t));
}
