import type { ProviderName, ProviderSetting, ProviderState } from "../api/generated/api.ts";

/** Each provider's name on screen: product names, never translated. */
export const PROVIDER_TITLES: Record<ProviderName, string> = {
  claude_code: "Claude Code",
  openai: "OpenAI API",
  claude_api: "Claude API",
  gemini: "Gemini API",
};

/**
 * The environment variables that set up an API provider: its key and its
 * model (`crates/server/src/ai/api.rs`, `providers_from_env`).
 */
export const API_SETUP: Record<Exclude<ProviderName, "claude_code">, [string, string]> = {
  openai: ["OPENAI_API_KEY", "AI_OPENAI_MODEL"],
  claude_api: ["ANTHROPIC_API_KEY", "AI_CLAUDE_MODEL"],
  gemini: ["GEMINI_API_KEY", "AI_GEMINI_MODEL"],
};

/** The list with the provider at `from` moved to `to`. */
export function moved(providers: ProviderState[], from: number, to: number): ProviderState[] {
  const list = [...providers];
  const [provider] = list.splice(from, 1);
  if (provider !== undefined) {
    list.splice(to, 0, provider);
  }
  return list;
}

/** What `PUT /api/ai/providers` takes: every provider in order, on or off. */
export function settingsOf(providers: ProviderState[]): ProviderSetting[] {
  return providers.map(({ name, enabled }) => ({ name, enabled }));
}

/**
 * How long ago, in words of `locale` ("3 minutes ago", "yesterday"):
 * minutes under an hour, hours under two days, days after.
 */
export function agoText(seconds: number, locale: string): string {
  const format = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return format.format(-minutes, "minute");
  }
  const hours = Math.floor(minutes / 60);
  if (hours < 48) {
    return format.format(-hours, "hour");
  }
  return format.format(-Math.floor(hours / 24), "day");
}
