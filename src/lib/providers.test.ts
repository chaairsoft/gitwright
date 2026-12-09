import { describe, expect, it } from "vitest";
import { AI_PROVIDER_PRESETS, findProviderPreset, isLocalAiBaseUrl } from "./providers";

describe("AI provider presets", () => {
  it("fills the base URL for a known provider", () => {
    expect(findProviderPreset("https://api.openai.com/v1")?.id).toBe("openai");
    expect(findProviderPreset("https://api.deepseek.com/v1")?.id).toBe("deepseek");
    expect(findProviderPreset("  https://api.anthropic.com/v1  ")?.id).toBe("anthropic");
    expect(findProviderPreset("https://api.openai.com/v1/")?.id).toBe("openai");
    expect(findProviderPreset("https://opencode.ai/inference/openai/v1")?.id).toBe(
      "opencode",
    );
    expect(findProviderPreset("https://opencode.ai/inference/go/openai/v1")?.id).toBe(
      "opencode-go",
    );
  });

  it("returns null for a custom endpoint", () => {
    expect(findProviderPreset("https://gateway.example.com/v1")).toBeNull();
    expect(findProviderPreset("")).toBeNull();
  });

  it("offers local presets and a custom entry", () => {
    expect(AI_PROVIDER_PRESETS.find((entry) => entry.id === "ollama")?.local).toBe(true);
    expect(AI_PROVIDER_PRESETS.find((entry) => entry.id === "lmstudio")?.local).toBe(true);
    expect(AI_PROVIDER_PRESETS.some((entry) => entry.id === "custom")).toBe(true);
  });

  it("detects endpoints that need no API key", () => {
    expect(isLocalAiBaseUrl("http://localhost:11434/v1")).toBe(true);
    expect(isLocalAiBaseUrl("http://127.0.0.1:1234/v1")).toBe(true);
    expect(isLocalAiBaseUrl("http://[::1]:8080/v1")).toBe(true);
    expect(isLocalAiBaseUrl("https://api.openai.com/v1")).toBe(false);
  });
});
