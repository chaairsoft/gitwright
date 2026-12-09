/**
 * AI providers that expose an OpenAI-compatible chat-completions API.
 *
 * The client stays provider-agnostic: selecting an entry only fills the base
 * URL. Providers with a different wire format (Azure's `api-key` header, for
 * example) can still be used through Custom once the client supports them.
 */
export interface AiProviderPreset {
  id: string;
  name: string;
  baseUrl: string;
  modelPlaceholder: string;
  /** A key is optional for a server running on this machine. */
  local?: boolean;
  /** The provider exposes this through an OpenAI-compatibility layer. */
  compatibility?: boolean;
  /** OpenCode expects the bare model id, without the opencode/ prefix. */
  opencode?: boolean;
  /** Some gateways expose the model list outside the chat base path. */
  modelsUrl?: string;
}

export const AI_PROVIDER_PRESETS: AiProviderPreset[] = [
  {
    id: "openai",
    name: "OpenAI",
    baseUrl: "https://api.openai.com/v1",
    modelPlaceholder: "gpt-…",
  },
  {
    id: "anthropic",
    name: "Anthropic",
    baseUrl: "https://api.anthropic.com/v1",
    modelPlaceholder: "claude-…",
    compatibility: true,
  },
  {
    id: "gemini",
    name: "Google Gemini",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
    modelPlaceholder: "gemini-…",
    compatibility: true,
  },
  {
    id: "xai",
    name: "xAI",
    baseUrl: "https://api.x.ai/v1",
    modelPlaceholder: "grok-…",
  },
  {
    id: "deepseek",
    name: "DeepSeek",
    baseUrl: "https://api.deepseek.com/v1",
    modelPlaceholder: "deepseek-…",
  },
  {
    id: "mistral",
    name: "Mistral",
    baseUrl: "https://api.mistral.ai/v1",
    modelPlaceholder: "mistral-…",
  },
  {
    id: "groq",
    name: "Groq",
    baseUrl: "https://api.groq.com/openai/v1",
    modelPlaceholder: "model-id",
  },
  {
    id: "openrouter",
    name: "OpenRouter",
    baseUrl: "https://openrouter.ai/api/v1",
    modelPlaceholder: "provider/model",
  },
  {
    id: "together",
    name: "Together",
    baseUrl: "https://api.together.xyz/v1",
    modelPlaceholder: "org/model",
  },
  {
    id: "fireworks",
    name: "Fireworks",
    baseUrl: "https://api.fireworks.ai/inference/v1",
    modelPlaceholder: "accounts/fireworks/models/…",
  },
  {
    id: "perplexity",
    name: "Perplexity",
    baseUrl: "https://api.perplexity.ai/chat/completions",
    modelPlaceholder: "sonar-…",
  },
  {
    id: "opencode",
    name: "OpenCode",
    baseUrl: "https://opencode.ai/inference/openai/v1",
    modelPlaceholder: "deepseek-v4.1-flash",
    compatibility: true,
    opencode: true,
    modelsUrl: "https://opencode.ai/inference/v1/models",
  },
  {
    id: "opencode-go",
    name: "OpenCode Go",
    baseUrl: "https://opencode.ai/inference/go/openai/v1",
    modelPlaceholder: "deepseek-v4.1-flash",
    compatibility: true,
    opencode: true,
    modelsUrl: "https://opencode.ai/inference/go/v1/models",
  },
  {
    id: "ollama",
    name: "Ollama",
    baseUrl: "http://localhost:11434/v1",
    modelPlaceholder: "llama3.2",
    local: true,
  },
  {
    id: "lmstudio",
    name: "LM Studio",
    baseUrl: "http://localhost:1234/v1",
    modelPlaceholder: "local-model",
    local: true,
  },
  {
    id: "custom",
    name: "Custom",
    baseUrl: "",
    modelPlaceholder: "provider/model-name",
  },
];

export function findProviderPreset(baseUrl: string): AiProviderPreset | null {
  const normalize = (value: string) => value.trim().replace(/\/+$/, "");
  const value = normalize(baseUrl);
  if (!value) return null;
  return (
    AI_PROVIDER_PRESETS.find((preset) => normalize(preset.baseUrl) === value) ?? null
  );
}

/** A server on this machine usually ignores the API key. */
export function isLocalAiBaseUrl(baseUrl: string): boolean {
  const value = baseUrl.trim();
  if (!value) return false;
  try {
    const url = new URL(value.includes("://") ? value : `http://${value}`);
    return ["localhost", "127.0.0.1", "[::1]", "0.0.0.0"].includes(url.hostname);
  } catch {
    return false;
  }
}
