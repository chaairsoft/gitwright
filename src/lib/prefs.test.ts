import { beforeEach, describe, expect, it } from "vitest";
import { DEFAULT_APPEARANCE, resetUiPreferences, usePrefs } from "./prefs";

describe("resetUiPreferences", () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.removeAttribute("data-reduce-motion");
    document.documentElement.removeAttribute("dir");
  });

  it("clears gitwright keys but keeps the onboarding flag", () => {
    localStorage.setItem("gitwright.theme", "light");
    localStorage.setItem("gitwright.lang", "ar");
    localStorage.setItem("gitwright.layouts.v1", "{}");
    localStorage.setItem("gitwright.onboarding.v1", "done");

    resetUiPreferences();

    expect(localStorage.getItem("gitwright.theme")).toBeNull();
    expect(localStorage.getItem("gitwright.lang")).toBeNull();
    expect(localStorage.getItem("gitwright.layouts.v1")).toBeNull();
    expect(localStorage.getItem("gitwright.onboarding.v1")).toBe("done");
  });

  it("restores the defaults", () => {
    usePrefs.setState({
      theme: "light",
      lang: "ar",
      appearance: { ...DEFAULT_APPEARANCE, accent: "custom" },
    });

    resetUiPreferences();
    const state = usePrefs.getState();

    expect(state.theme).toBe("dark");
    expect(state.lang).toBe("en");
    expect(state.appearance.accent).toBe(DEFAULT_APPEARANCE.accent);
    expect(state.appearance.customAccent).toBe(DEFAULT_APPEARANCE.customAccent);
  });
});
