import type {
  VoiceConversionEvent,
  VoiceConversionStartRequest,
  VoiceConversionDevice,
  VoiceConversionModel
} from "./conversion";
import type { LocalVoiceModel, LocalVoiceModelConsent } from "./model-library";

export interface VoiceConversionPreloadOptions {
  readonly contextBridge: {
    exposeInMainWorld(name: "brightdeskVoiceConversion", api: BrightdeskVoiceConversionBridgeV1): void;
  };
  readonly ipcRenderer: {
    invoke(channel: string, ...args: unknown[]): Promise<unknown>;
    on(channel: string, listener: (event: unknown, payload: VoiceConversionEvent) => void): void;
    removeListener(channel: string, listener: (event: unknown, payload: VoiceConversionEvent) => void): void;
  };
  readonly approvedModelIds: Set<string>;
}

export interface BrightdeskVoiceConversionBridgeV1 {
  armMicrophone(): Promise<{ readonly granted: true }>;
  listInputDevices(): Promise<readonly VoiceConversionDevice[]>;
  listOutputDevices(): Promise<readonly VoiceConversionDevice[]>;
  listLocalModels(): Promise<readonly LocalVoiceModel[]>;
  approveLocalModel(modelId: string, consent: Omit<LocalVoiceModelConsent, "modelId">): Promise<{ readonly modelId: string; readonly approved: true }>;
  revokeLocalModel(modelId: string): Promise<{ readonly modelId: string; readonly approved: false }>;
  start(request: VoiceConversionStartRequest): Promise<{ readonly sessionId: string }>;
  stop(sessionId: string): Promise<void>;
  cancel(sessionId: string): Promise<void>;
  onEvent(listener: (event: VoiceConversionEvent) => void): () => void;
}

export declare function exposeVoiceConversionBridge(
  options: VoiceConversionPreloadOptions
): BrightdeskVoiceConversionBridgeV1;

export { VOICE_CONVERSION_IPC } from "./channels";

declare global {
  interface Window {
    readonly brightdeskVoiceConversion: BrightdeskVoiceConversionBridgeV1;
  }
}
