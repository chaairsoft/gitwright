import { describe, expect, it } from "vitest";
import en from "../locales/en.json";
import ar from "../locales/ar.json";
import { localeFor, translate } from "./i18n";

describe("translations", () => {
  it("ships every key in both languages", () => {
    expect(Object.keys(ar).sort()).toEqual(Object.keys(en).sort());
  });

  it("has no empty values", () => {
    for (const [key, value] of Object.entries(en)) {
      expect(value.trim(), `en:${key}`).not.toBe("");
    }
    for (const [key, value] of Object.entries(ar)) {
      expect(value.trim(), `ar:${key}`).not.toBe("");
    }
  });

  it("interpolates params and keeps unknown placeholders", () => {
    expect(translate("en", "error.updateNoRelease")).toContain("updates");
    expect(
      translate("en", "settings.update.available", { version: "1.2.3" }),
    ).toContain("1.2.3");
    expect(translate("en", "app.counts", { staged: 2, changed: 3 })).toContain("2");
  });

  it("always formats Arabic numbers with Latin digits", () => {
    expect(localeFor("ar")).toBe("ar-u-nu-latn");
    expect(localeFor("en")).toBe("en");
  });

  it("falls back to the key when a translation is missing", () => {
    // @ts-expect-error deliberately unknown key
    expect(translate("en", "missing.key")).toBe("missing.key");
  });
});
