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

export interface DictationInsertionLease {
  isValid(): boolean;
  insertProvisional(input: { segmentId: string; revision: number; text: string }): void;
  replaceProvisional(input: { segmentId: string; previousRevision: number; revision: number; text: string }): void;
  commitProvisional(input: { segmentId: string; revision: number; text?: string }): void;
  insertFinal(input: { segmentId: string; revision: number; text: string }): void;
  rollbackProvisional(input: { segmentId: string; revision: number }): void;
  close(input: { reason: string }): void;
}
export interface TranscriptInsertionSessionOptions {
  readonly sessionId: string;
  readonly lease: DictationInsertionLease;
  readonly onDegraded?: (code: "audio-xrun" | "audio-overflow" | "input-discontinuity") => void;
}
export class TranscriptInsertionSession {
  constructor(options: TranscriptInsertionSessionOptions);
  readonly isClosed: boolean;
  readonly closeReason: string | null;
  readonly lastSequence: number;
  apply(event: DictationEvent): { accepted: boolean; reason: string };
  cancel(reason?: string): void;
}
