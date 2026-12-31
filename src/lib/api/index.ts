import { inTauri } from "./env";
import type { MailboApi } from "./types";

export type * from "./types";
export { ApiError, errorMessage } from "./errors";
export { inTauri } from "./env";

let adapter: Promise<MailboApi> | null = null;

function load(): Promise<MailboApi> {
  adapter ??= inTauri
    ? import("./tauri").then((m) => m.createTauriApi())
    : import("./mock").then((m) => {
        const mock = m.createMockApi();
        if (import.meta.env.DEV) Object.assign(window, { __mailboMock: mock });
        return mock;
      });
  return adapter;
}

/** Replaces the adapter, for tests. */
export function setApiAdapter(next: MailboApi) {
  adapter = Promise.resolve(next);
}

/**
 * The single entry point to the backend. Each method forwards to the adapter,
 * which is loaded lazily so the mock never runs inside Tauri.
 */
export const api: MailboApi = new Proxy({} as MailboApi, {
  get(_target, prop) {
    if (prop === "then") return undefined;
    return (...args: unknown[]) => load().then((a) => (a[prop as keyof MailboApi] as (...x: unknown[]) => Promise<unknown>)(...args));
  },
});
