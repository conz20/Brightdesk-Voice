export type DictationDeviceChoice =
  | { readonly kind: "system-default" }
  | { readonly kind: "explicit"; readonly deviceId: string };

export interface DictationStartRequest {
  readonly languageTag: string;
  readonly device: DictationDeviceChoice;
}

export interface DictationInputDevice {
  readonly deviceId: string;
  readonly label: string;
  readonly isSystemDefault: boolean;
}

export type DictationEvent =
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "started"; readonly recognitionMode: "streaming" | "utterance" }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "partial" | "final"; readonly segmentId: string; readonly revision: number; readonly text: string; readonly languageTag?: string; readonly startMs?: number; readonly endMs?: number }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "degraded"; readonly code: "audio-xrun" | "audio-overflow" | "input-discontinuity" }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "stopped" | "cancelled" }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "failed"; readonly code: DictationErrorCode };

export type DictationErrorCode =
  | "permission-denied" | "no-input-device" | "device-busy" | "device-disappeared"
  | "unsupported-device-format" | "unsupported-language" | "model-unavailable"
  | "model-invalid" | "resource-limit" | "session-already-active" | "invalid-session"
  | "capture-failed" | "recognition-failed" | "shutdown-failed";


export declare function validateDictationStartRequest(
  request: unknown,
  options?: { readonly approvedLanguageTags?: Set<string> }
): string[];

export declare function validateDictationEvent(event: unknown): string[];

export declare class DictationEventStream {
  constructor(sessionId: string);
  accept(event: unknown): { readonly accepted: boolean; readonly errors: readonly string[] };
  readonly isTerminal: boolean;
  readonly lastSequence: number;
}

export interface BrightdeskDictationBridgeV1 {
  listInputDevices(): Promise<readonly DictationInputDevice[]>;
  start(request: DictationStartRequest): Promise<{ readonly sessionId: string }>;
  stop(sessionId: string): Promise<void>;
  cancel(sessionId: string): Promise<void>;
  onEvent(listener: (event: DictationEvent) => void): () => void;
}


declare global {
  interface Window {
    readonly brightdeskDictation: BrightdeskDictationBridgeV1;
  }
}

export declare const MAX_TRANSCRIPT_SEGMENTS: 4096;
