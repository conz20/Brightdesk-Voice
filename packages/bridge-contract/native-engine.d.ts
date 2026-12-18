import type { DictationEngineAdapter } from "./host";

export interface NativeVoiceEngineAdapterOptions {
  /** Absolute path to the packaged Brightdesk Voice native-host executable. */
  readonly executablePath: string;
  readonly environment?: Readonly<Record<string, string>>;
  readonly startupTimeoutMs?: number;
  readonly requestTimeoutMs?: number;
  readonly maxPendingRequests?: number;
  readonly maxLineBytes?: number;
}

export declare function createNativeVoiceEngineAdapter(
  options: NativeVoiceEngineAdapterOptions
): DictationEngineAdapter;
