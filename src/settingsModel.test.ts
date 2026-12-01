import { describe, expect, it } from "vitest";
import { isLocaleCode, localeInUse, nearestTextScale, parseDecimal, storedAllowance } from "./settingsModel";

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
