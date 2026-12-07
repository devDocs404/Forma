import type { Material } from "./api";

const CURRENCY_KEY = "forma.currency";
export const getCurrency = () => localStorage.getItem(CURRENCY_KEY) ?? "$";
export const setCurrency = (c: string) => localStorage.setItem(CURRENCY_KEY, c);

export const mm = (v: number) => `${v.toFixed(2)} mm`;
export const cm3 = (mm3: number) => `${(mm3 / 1000).toFixed(2)} cm³`;
export const cm2 = (mm2: number) => `${(mm2 / 100).toFixed(2)} cm²`;
export const grams = (g: number) => (g >= 1000 ? `${(g / 1000).toFixed(2)} kg` : `${g.toFixed(1)} g`);
export const money = (v: number) => `${getCurrency()}${v.toFixed(2)}`;
export const int = (n: number) => n.toLocaleString();

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

export const date = (ms: number) => new Date(ms).toLocaleString();
export const costPerGram = (m: Material) => (m.spoolWeightG > 0 ? m.spoolPrice / m.spoolWeightG : 0);
