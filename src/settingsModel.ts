const DECIMAL_TEXT = /^\d+(\.\d{0,2})?$/;

export const TEXT_SCALES = [1, 1.15, 1.3] as const;

export function parseDecimal(text: string): number | null {
  return DECIMAL_TEXT.test(text) ? Number(text) : null;
}

export function nearestTextScale(scale: number): number {
  return TEXT_SCALES.reduce((best, z) => (Math.abs(z - scale) < Math.abs(best - scale) ? z : best), TEXT_SCALES[0]);
}

export function storedAllowance(override: number): string {
  return override ? String(override) : "";
}

export function messageOf(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

export const SYSTEM_LOCALE = "system";
const FALLBACK_LOCALE = "en-US";
// Same shape the backend accepts: language, optional script, optional region.
const LOCALE_CODE = /^[A-Za-z]{2,3}(-[A-Za-z]{4})?(-([A-Za-z]{2}|\d{3}))?$/;

export function isLocaleCode(code: string): boolean {
  if (!LOCALE_CODE.test(code)) return false;
  try {
    return Intl.getCanonicalLocales(code).length === 1;
  } catch {
    return false;
  }
}

/** The locale numbers and dates are formatted with: the chosen code, else the macOS region locale. */
export function localeInUse(locale: string, systemLocale: string | undefined): string {
  if (locale !== SYSTEM_LOCALE && isLocaleCode(locale)) return locale;
  return systemLocale && isLocaleCode(systemLocale) ? systemLocale : FALLBACK_LOCALE;
}
