import { beforeEach, describe, expect, it } from "vitest";
import { ago, aic, axisValue, cellAic, count, localeSample, longDate, monthDay, monthName, pct, resetDay, setLocale, short, time, tokens, weekdayDate } from "./format";

beforeEach(() => setLocale("en-US"));

describe("AIC formats", () => {
  it("groups thousands for totals", () => {
    expect(aic(176)).toBe("176");
    expect(aic(10500)).toBe("10,500");
  });
  it("shows two decimals under 10, one under 100 and none above", () => {
    expect(aic(1.234)).toBe("1.23");
    expect(aic(42.31)).toBe("42.3");
    expect(aic(206.4)).toBe("206");
  });
  it("rounds before it picks the bracket", () => {
    expect(aic(9.996)).toBe("10.0");
    expect(aic(9.994)).toBe("9.99");
    expect(aic(99.96)).toBe("100");
    expect(aic(999.7)).toBe("1,000");
  });
  it("keeps zero and sub-cent values readable", () => {
    expect(aic(0)).toBe("0");
    expect(aic(0.004)).toBe("<0.01");
    expect(aic(0.01)).toBe("0.01");
  });
  it("keeps the sign on negative values", () => {
    expect(aic(-5.5)).toBe("-5.50");
  });
  it("keeps calendar cells short", () => {
    expect(cellAic(8.34)).toBe("8.3");
    expect(cellAic(12.4)).toBe("12");
    expect(cellAic(640)).toBe("640");
    expect(cellAic(1000)).toBe("1k");
    expect(cellAic(1240)).toBe("1.2k");
    expect(cellAic(12400)).toBe("12k");
  });
  it("rounds calendar cells before it switches to thousands", () => {
    expect(cellAic(999.6)).toBe("1k");
    expect(cellAic(9.96)).toBe("10");
    expect(cellAic(0.996)).toBe("1.0");
  });
  it("keeps small calendar values distinguishable", () => {
    expect(cellAic(0.12)).toBe("0.12");
  });
  it("shows the short form used in legends", () => {
    expect(short(3.3)).toBe("3.3");
    expect(short(1234)).toBe("1,234");
    expect(short(999.6)).toBe("1,000");
  });
  it("counts whole numbers", () => {
    expect(count(1234.4)).toBe("1,234");
  });
});

describe("token formats", () => {
  it("shortens tokens without trailing .0", () => {
    expect(tokens(295000)).toBe("295k");
    expect(tokens(19100)).toBe("19.1k");
    expect(tokens(1_000_000)).toBe("1M");
    expect(tokens(600_000_000)).toBe("600M");
  });
  it("moves to the next unit instead of printing 1000k or 1000M", () => {
    expect(tokens(999_400)).toBe("999k");
    expect(tokens(999_960)).toBe("1M");
    expect(tokens(999_999)).toBe("1M");
    expect(tokens(999_999_999)).toBe("1B");
  });
  it("keeps small counts whole", () => {
    expect(tokens(0)).toBe("0");
    expect(tokens(12)).toBe("12");
    expect(tokens(999)).toBe("999");
    expect(tokens(1_234_567)).toBe("1.2M");
  });
});

describe("axis labels", () => {
  it("uses one precision per axis", () => {
    expect([0, 5, 10, 15].map((v) => axisValue(v, 5, "aic"))).toEqual(["0", "5", "10", "15"]);
    expect([0, 0.5, 1].map((v) => axisValue(v, 0.5, "aic"))).toEqual(["0.0", "0.5", "1.0"]);
    expect(axisValue(20000, 10000, "aic")).toBe("20,000");
  });
});

describe("ago", () => {
  const now = Date.UTC(2026, 10, 20, 12);
  it("says just now for the first minute", () => {
    expect(ago(now - 59_000, now)).toBe("just now");
    expect(ago(null, now)).toBe("never");
  });
  it("counts minutes up to the hour", () => {
    expect(ago(now - 60_000, now)).toBe("1 min ago");
    expect(ago(now - 3_569_000, now)).toBe("59 min ago");
  });
  it("never says 60 min ago; it moves to hours at the boundary", () => {
    expect(ago(now - 3_570_000, now)).toBe("1 h ago");
    expect(ago(now - 3_600_000, now)).toBe("1 h ago");
  });
  it("counts hours up to a day, then shows the date", () => {
    expect(ago(now - 23 * 3_600_000, now)).toBe("23 h ago");
    expect(ago(now - 86_340_000, now)).toBe(monthDay(now - 86_340_000));
  });
});

describe("the configured locale", () => {
  const dec1 = Date.UTC(2026, 11, 1, 12);
  it("formats numbers the Turkish way under tr-TR", () => {
    setLocale("tr-TR");
    expect(aic(1234.56)).toBe("1.235");
    expect(aic(1.234)).toBe("1,23");
    expect(aic(42.31)).toBe("42,3");
    expect(cellAic(1240)).toBe("1,2k");
    expect(short(3.3)).toBe("3,3");
    expect(tokens(19100)).toBe("19,1k");
    expect(count(1234.4)).toBe("1.234");
    expect(axisValue(0.5, 0.5, "aic")).toBe("0,5");
    expect(pct(0.42)).toBe("%42");
  });
  it("formats numbers the US way under en-US", () => {
    setLocale("en-US");
    expect(aic(1234.56)).toBe("1,235");
    expect(aic(1.234)).toBe("1.23");
    expect(cellAic(1240)).toBe("1.2k");
    expect(tokens(19100)).toBe("19.1k");
    expect(axisValue(20000, 10000, "aic")).toBe("20,000");
    expect(pct(0.42)).toBe("42%");
  });
  it("formats numbers the German way under de-DE", () => {
    setLocale("de-DE");
    expect(aic(10500)).toBe("10.500");
    expect(aic(9.994)).toBe("9,99");
    expect(short(1234)).toBe("1.234");
    expect(tokens(1_234_567)).toBe("1,2M");
    expect(pct(0.42)).toBe("42\u00a0%");
  });
  it("writes dates in the locale's language and order", () => {
    setLocale("tr-TR");
    expect(resetDay(dec1)).toBe("1 Ara");
    expect(monthName(dec1)).toBe("Aralık");
    setLocale("de-DE");
    expect(resetDay(dec1)).toBe("1. Dez.");
    expect(monthName(dec1)).toBe("Dezember");
    setLocale("en-US");
    expect(resetDay(dec1)).toBe("Dec 1");
    expect(monthName(dec1)).toBe("December");
  });
  it("uses the same locale for local dates and times", () => {
    const local = new Date(2026, 11, 1, 9, 5).getTime();
    setLocale("tr-TR");
    expect(monthDay(local)).toBe("1 Ara");
    expect(weekdayDate(local)).toBe("1 Ara Sal");
    expect(longDate(local)).toBe("1 Ara Salı");
    expect(time(local)).toBe("09:05");
    setLocale("en-US");
    expect(weekdayDate(local)).toBe("Tue, Dec 1");
    expect(longDate(local)).toBe("Tuesday, Dec 1");
    expect(time(local)).toBe("09:05 AM");
  });
});

describe("Locale sample", () => {
  const dec1 = new Date(2026, 11, 1, 12).getTime();
  it("shows a sample AIC number and a date in the given locale", () => {
    expect(localeSample("tr-TR", dec1)).toBe("1.234,56 · 1 Ara 2026");
    expect(localeSample("en-US", dec1)).toBe("1,234.56 · Dec 1, 2026");
  });
  it("leaves the locale in use alone", () => {
    localeSample("de-DE", dec1);
    expect(aic(10500)).toBe("10,500");
  });
});
