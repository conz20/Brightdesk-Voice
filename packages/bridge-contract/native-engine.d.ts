import type { DictationEngineAdapter } from "./host";
import type { VoiceConversionEngineAdapter } from "./conversion-host";

export interface NativeVoiceEngineAdapterOptions {
  /** Absolute path to the one packaged Brightdesk Voice native-host executable. */
  readonly executablePath: string;
  readonly environment?: Readonly<Record<string, string>>;
  /** Absolute local model-library directory, passed only to the trusted native process. */
  readonly modelDirectory?: string;
  /** Absolute installed dictation folder (runtime/ and model/), passed only to the trusted native process. */
  readonly dictationDirectory?: string;
  readonly startupTimeoutMs?: number;
  readonly requestTimeoutMs?: number;
  /** Limit for listing and loading local models, which can be several gigabytes. */
  readonly modelRequestTimeoutMs?: number;
  readonly maxPendingRequests?: number;
  readonly maxLineBytes?: number;
  /** Trusted main-process IDs for local RVC models admitted by the app's catalogue. */
  readonly approvedModelIds?: Set<string>;
}

export interface NativeVoiceEngineAdapter extends DictationEngineAdapter {
  /** Independent conversion contract carried by the same bounded child process. */
  readonly voiceConversion: VoiceConversionEngineAdapter;
}

export declare function createNativeVoiceEngineAdapter(
  options: NativeVoiceEngineAdapterOptions
): NativeVoiceEngineAdapter;
