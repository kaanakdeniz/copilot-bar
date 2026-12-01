import { describe, expect, it } from "vitest";
import { chooseLocale, isLocaleCode, LOCALE_CHOICES, localeInUse, nearestTextScale, pickedLocale, parseDecimal, storedAllowance, toggleWorkday, workdayToggles } from "./settingsModel";

describe("parseDecimal", () => {
  it("accepts whole numbers and up to two decimals", () => {
    expect(parseDecimal("300")).toBe(300);
    expect(parseDecimal("12.5")).toBe(12.5);
    expect(parseDecimal("12.25")).toBe(12.25);
    expect(parseDecimal("7.")).toBe(7);
  });
  it("rejects text that is not a plain decimal", () => {
    expect(parseDecimal("")).toBeNull();
    expect(parseDecimal(".")).toBeNull();
    expect(parseDecimal(".5")).toBeNull();
    expect(parseDecimal("1.2.3")).toBeNull();
    expect(parseDecimal("12.255")).toBeNull();
    expect(parseDecimal("-1")).toBeNull();
    expect(parseDecimal("1e3")).toBeNull();
  });
});

describe("nearestTextScale", () => {
  it("keeps an offered scale and snaps anything else to the closest one", () => {
    expect(nearestTextScale(1)).toBe(1);
    expect(nearestTextScale(1.15)).toBe(1.15);
    expect(nearestTextScale(1.1)).toBe(1.15);
    expect(nearestTextScale(1.2)).toBe(1.15);
    expect(nearestTextScale(1.5)).toBe(1.3);
    expect(nearestTextScale(0.9)).toBe(1);
  });
});

describe("storedAllowance", () => {
  it("shows an empty field when no override is set", () => {
    expect(storedAllowance(0)).toBe("");
    expect(storedAllowance(300)).toBe("300");
    expect(storedAllowance(12.5)).toBe("12.5");
  });
});

describe("Locale", () => {
  it("uses the macOS region locale for system", () => {
    expect(localeInUse("system", "tr-TR")).toBe("tr-TR");
  });
  it("uses a chosen locale code over the region", () => {
    expect(localeInUse("de-DE", "tr-TR")).toBe("de-DE");
  });
  it("falls back to the region when the code is not valid", () => {
    expect(localeInUse("not a locale", "tr-TR")).toBe("tr-TR");
    expect(localeInUse("", "tr-TR")).toBe("tr-TR");
  });
  it("falls back to en-US when the region locale is missing or not valid", () => {
    expect(localeInUse("system", "")).toBe("en-US");
    expect(localeInUse("system", undefined)).toBe("en-US");
  });
  it("accepts locale codes the platform knows and rejects others", () => {
    for (const code of ["tr-TR", "en-US", "pt-BR", "ja", "zh-Hant-TW"]) expect(isLocaleCode(code)).toBe(true);
    for (const code of ["", "system", "Turkish", "tr_TR", "en-US; x"]) expect(isLocaleCode(code)).toBe(false);
  });
});

describe("Locale picker", () => {
  it("offers System, the six listed locales and Custom", () => {
    expect(LOCALE_CHOICES).toEqual(["system", "en-US", "en-GB", "tr-TR", "de-DE", "fr-FR", "ja-JP", "custom"]);
  });
  it("saves a locale chosen from the list", () => {
    expect(chooseLocale("de-DE", "")).toEqual({ locale: "de-DE" });
    expect(chooseLocale("system", "")).toEqual({ locale: "system" });
  });
  it("saves a valid custom code, trimmed and in canonical form", () => {
    expect(chooseLocale("custom", " pt-br ")).toEqual({ locale: "pt-BR" });
  });
  it("does not save a custom code the platform doesn't recognise, and says why", () => {
    for (const code of ["", "Turkish", "tr_TR", "xx-XX", "en-US; x"]) {
      const choice = chooseLocale("custom", code);
      expect(choice, code).not.toHaveProperty("locale");
      expect(choice).toHaveProperty("error", expect.stringMatching(/locale code/));
    }
  });
  it("shows a stored Locale as its list entry, or as Custom when it isn't listed", () => {
    expect(pickedLocale("system")).toBe("system");
    expect(pickedLocale("ja-JP")).toBe("ja-JP");
    expect(pickedLocale("pt-BR")).toBe("custom");
  });
});

describe("Workday toggles", () => {
  it("follow the week-start order and show which days are Workdays", () => {
    expect(workdayToggles([1, 2, 3, 4, 5], true).map((t) => [t.day, t.on])).toEqual([[1, true], [2, true], [3, true], [4, true], [5, true], [6, false], [0, false]]);
    expect(workdayToggles([0, 1, 2, 3, 4], false).map((t) => [t.day, t.on])).toEqual([[0, true], [1, true], [2, true], [3, true], [4, true], [5, false], [6, false]]);
  });
  it("lock the last toggle that is on", () => {
    expect(workdayToggles([3], true).filter((t) => t.locked).map((t) => t.day)).toEqual([3]);
    expect(workdayToggles([3, 4], true).some((t) => t.locked)).toBe(false);
  });
  it("turn a day on or off and keep the days in order", () => {
    expect(toggleWorkday([1, 2, 3, 4, 5], 0)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(toggleWorkday([0, 1, 2, 3, 4, 5], 5)).toEqual([0, 1, 2, 3, 4]);
  });
  it("never turn off the last Workday", () => {
    expect(toggleWorkday([2], 2)).toEqual([2]);
  });
});
