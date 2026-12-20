export type VoiceConversionDeviceChoice =
  | { readonly kind: "system-default" }
  | { readonly kind: "explicit"; readonly deviceId: string };

export interface VoiceConversionAudioFormat {
  readonly sampleRateHz: number;
  readonly channelCount: number;
}

export interface VoiceConversionStartRequest {
  readonly modelId: string;
  readonly inputDevice: VoiceConversionDeviceChoice;
  readonly outputDevice: VoiceConversionDeviceChoice;
  readonly inputFormat: VoiceConversionAudioFormat;
  readonly outputFormat: VoiceConversionAudioFormat;
}

export interface VoiceConversionModel {
  /** Content-derived opaque ID. Replaced model files receive a different ID. */
  readonly modelId: string;
  readonly displayName: string;
  readonly architecture: string;
  readonly version: string;
  readonly sampleRateHz: number;
  readonly featureDims: number;
  readonly usesF0: boolean;
  /** Claims read from local model metadata; never verified by Brightdesk. */
  readonly authorClaim: string;
  readonly licenseClaim: string;
  readonly sizeBytes: number;
}

export interface VoiceConversionDevice {
  readonly deviceId: string;
  readonly label: string;
  readonly isSystemDefault: boolean;
}

/** What the packaged native engine can do on this platform. Contains no device or user data. */
export interface VoiceCapabilities {
  readonly adapterVersion: 1;
  readonly runtimeVersion: string;
  readonly platform: string;
  readonly architecture: string;
  /** False until a reviewed local speech-recognition model is admitted. */
  readonly dictation: boolean;
  readonly voiceConversion: boolean;
  readonly hardwareAcceleration: boolean;
}

export type VoiceConversionErrorCode =
  | "permission-denied" | "no-input-device" | "no-output-device"
  | "device-busy" | "device-disappeared" | "unsupported-device-format"
  | "model-unavailable" | "model-invalid" | "resource-limit"
  | "session-already-active" | "invalid-session" | "capture-failed"
  | "conversion-failed" | "render-failed" | "shutdown-failed" | "consent-required";

export type VoiceConversionEvent =
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "started" }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "metrics"; readonly inputFrames: number; readonly outputFrames: number; readonly processingMicros: number; readonly latencyMicros?: number }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "degraded"; readonly code: "audio-xrun" | "input-discontinuity" | "output-underrun" | "output-discontinuity" }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "stopped" | "cancelled" }
  | { readonly version: 1; readonly sessionId: string; readonly eventSequence: number; readonly type: "failed"; readonly code: VoiceConversionErrorCode };

export declare function validateVoiceConversionStartRequest(
  request: unknown,
  options?: { readonly approvedModelIds?: Set<string> }
): string[];

export declare function validateVoiceConversionEvent(event: unknown): string[];

export declare class VoiceConversionEventStream {
  constructor(sessionId: string);
  accept(event: unknown): { readonly accepted: boolean; readonly errors: readonly string[] };
  readonly isStarted: boolean;
  readonly isTerminal: boolean;
  readonly lastSequence: number;
}

export declare const VOICE_CONVERSION_ERROR_CODES: readonly VoiceConversionErrorCode[];
