/**
 * What the runner records about the device, once per browser (step 3.5b):
 * the screen in CSS pixels and its pixel ratio always, the model only where
 * the browser tells it (Chromium's User-Agent Client Hints, which need a
 * secure context: never on the classroom's plain `http`). No other
 * fingerprint is taken.
 */
import type { Recorded } from "./recorder.ts";

/** Where this browser keeps the id its device info was recorded for. */
const DEVICE_INFO_KEY = "integrity:device-info";

/** How long the model is waited for. */
const MODEL_WAIT_MS = 1000;

/** Longest model kept, in characters (the server's limit). */
const MAX_MODEL = 64;

/** The screen sides the server takes, in CSS pixels. */
const SCREEN = { min: 1, max: 10_000 };

/** The pixel ratios the server takes, in percent. */
const DPR_PCT = { min: 50, max: 800 };

/** The part of `navigator.userAgentData` read here (not in TypeScript's DOM types). */
interface UserAgentData {
  getHighEntropyValues: (hints: string[]) => Promise<{ model?: string }>;
}

/** `value` rounded and kept within `range`. */
function within(value: number, range: { min: number; max: number }): number {
  const rounded = Number.isFinite(value) ? Math.round(value) : range.min;
  return Math.min(range.max, Math.max(range.min, rounded));
}

/** The device's model, or `undefined` when the browser does not tell it within a second. */
async function modelOf(): Promise<string | undefined> {
  const data = (navigator as Navigator & { userAgentData?: UserAgentData }).userAgentData;
  if (!window.isSecureContext || data === undefined) {
    return undefined;
  }
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<undefined>((resolve) => {
    timer = setTimeout(() => resolve(undefined), MODEL_WAIT_MS);
  });
  try {
    const values = await Promise.race([data.getHighEntropyValues(["model"]), late]);
    // Whole characters: a cut surrogate pair would not read on the server.
    const model = [...(values?.model?.trim() ?? "")].slice(0, MAX_MODEL).join("");
    return model === "" ? undefined : model;
  } catch (error) {
    console.warn("Could not read the device model", error);
    return undefined;
  } finally {
    clearTimeout(timer);
  }
}

/** Whether this browser has not recorded the info of `device` yet. */
export function needsDeviceInfo(device: string): boolean {
  try {
    return localStorage.getItem(DEVICE_INFO_KEY) !== device;
  } catch {
    return true;
  }
}

/** Notes that the server took the info of `device`. */
export function deviceInfoRecorded(device: string): void {
  try {
    localStorage.setItem(DEVICE_INFO_KEY, device);
  } catch (error) {
    console.warn("Could not note the device info", error);
  }
}

/** The `device_info` event of `device`: screen and pixel ratio, and the model when known. */
export async function deviceInfo(device: string): Promise<Recorded> {
  const model = await modelOf();
  return {
    kind: "device_info",
    device,
    model,
    screen_w: within(screen.width, SCREEN),
    screen_h: within(screen.height, SCREEN),
    dpr_pct: within(window.devicePixelRatio * 100, DPR_PCT),
  };
}
