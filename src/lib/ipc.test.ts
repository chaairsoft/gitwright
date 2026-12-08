import { describe, expect, it } from "vitest";
import { errorCode, errorText } from "./ipc";
import { usePrefs } from "./prefs";

describe("errorText", () => {
  it("translates a Rust error code", () => {
    usePrefs.setState({ lang: "en" });
    const text = errorText({ code: "gitAuth", detail: "fatal: Authentication failed" });
    expect(text).toContain("credential helper");
    expect(text).not.toContain("fatal:");
  });

  it("uses the Arabic dictionary", () => {
    usePrefs.setState({ lang: "ar" });
    const text = errorText({ code: "repoNotFound", detail: "Repository not found" });
    expect(text).toContain("المستودع غير موجود");
    usePrefs.setState({ lang: "en" });
  });

  it("keeps the detail when the code is unknown", () => {
    expect(errorText({ code: "unknown", detail: "boom in the model" })).toBe(
      "boom in the model",
    );
  });

  it("keeps the detail when the code has no translation", () => {
    expect(errorText({ code: "futureCode", detail: "specific detail" })).toBe(
      "specific detail",
    );
  });

  it("handles plain strings and Error objects", () => {
    expect(errorText("plain failure")).toBe("plain failure");
    expect(errorText(new Error("from js"))).toBe("from js");
  });

  it("never renders an empty message", () => {
    expect(errorText({ code: "unknown", detail: "" })).toBe("Something went wrong.");
  });
});

describe("errorCode", () => {
  it("reads the code from an object", () => {
    expect(errorCode({ code: "cancelled", detail: "" })).toBe("cancelled");
  });

  it("returns null for other errors", () => {
    expect(errorCode(new Error("x"))).toBeNull();
    expect(errorCode("x")).toBeNull();
  });
});
