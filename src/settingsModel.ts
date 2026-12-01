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

/** Whether the platform recognises `code` as a locale it can format numbers and dates in. */
export function isLocaleCode(code: string): boolean {
  if (!LOCALE_CODE.test(code)) return false;
  try {
    return Intl.getCanonicalLocales(code).length === 1
      && Intl.NumberFormat.supportedLocalesOf(code, { localeMatcher: "lookup" }).length === 1
      && Intl.DateTimeFormat.supportedLocalesOf(code, { localeMatcher: "lookup" }).length === 1;
  } catch {
    return false;
  }
}

/** The locale numbers and dates are formatted with: the chosen code, else the macOS region locale. */
export function localeInUse(locale: string, systemLocale: string | undefined): string {
  if (locale !== SYSTEM_LOCALE && isLocaleCode(locale)) return locale;
  return systemLocale && isLocaleCode(systemLocale) ? systemLocale : FALLBACK_LOCALE;
}

export const CUSTOM_LOCALE = "custom";
export const LISTED_LOCALES = ["en-US", "en-GB", "tr-TR", "de-DE", "fr-FR", "ja-JP"] as const;
/** What the Locale picker offers: System, the listed locales, then Custom…. */
export const LOCALE_CHOICES = [SYSTEM_LOCALE, ...LISTED_LOCALES, CUSTOM_LOCALE] as const;

export type LocaleChoice = { locale: string } | { error: string };

/** The Locale to save for a picker choice, or why a custom code can't be saved. */
export function chooseLocale(choice: string, customCode: string): LocaleChoice {
  if (choice !== CUSTOM_LOCALE) return { locale: choice };
  const code = customCode.trim();
  if (!code) return { error: "Type a locale code such as pt-BR." };
  if (!isLocaleCode(code)) return { error: `“${code}” isn't a locale code this Mac recognises. Try one such as pt-BR.` };
  return { locale: Intl.getCanonicalLocales(code)[0] };
}

/** The picker entry a stored Locale shows as: System, a listed locale, or Custom…. */
export function pickedLocale(locale: string): string {
  return (LOCALE_CHOICES as readonly string[]).includes(locale) ? locale : CUSTOM_LOCALE;
}

export interface WorkdayToggle { day: number; on: boolean; locked: boolean }

/** The seven day toggles in the week-start order; days count from Sunday (0), like `Date.getDay()`. The last toggle that is on is locked. */
export function workdayToggles(workdays: number[], weekStartsMonday: boolean): WorkdayToggle[] {
  const order = weekStartsMonday ? [1, 2, 3, 4, 5, 6, 0] : [0, 1, 2, 3, 4, 5, 6];
  const only = workdays.length === 1;
  return order.map((day) => { const on = workdays.includes(day); return { day, on, locked: on && only }; });
}

/** Turns `day` on or off, keeping the days in order; the last Workday stays on. */
export function toggleWorkday(workdays: number[], day: number): number[] {
  if (!workdays.includes(day)) return [...workdays, day].sort((a, b) => a - b);
  return workdays.length > 1 ? workdays.filter((d) => d !== day) : workdays;
}
