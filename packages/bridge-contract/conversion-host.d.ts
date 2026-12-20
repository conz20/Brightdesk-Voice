import type {
  VoiceCapabilities,
  VoiceConversionDevice,
  VoiceConversionEvent,
  VoiceConversionModel,
  VoiceConversionStartRequest
} from "./conversion";
import type { LocalVoiceModelLibrary } from "./model-library";

export interface VoiceConversionIpcMainEvent {
  readonly sender: {
    readonly id: number;
    isDestroyed?(): boolean;
    send(channel: string, event: VoiceConversionEvent): void;
  };
  readonly senderFrame?: {
    readonly url?: string;
    /** Null for the top-level frame. Electron has no isMainFrame property here. */
    readonly parent: object | null;
  } | null;
}

export interface VoiceConversionEngineAdapter {
  getCapabilities(): Promise<VoiceCapabilities>;
  listInputDevices(): Promise<readonly VoiceConversionDevice[]>;
  listOutputDevices(): Promise<readonly VoiceConversionDevice[]>;
  listLocalModels(): Promise<readonly VoiceConversionModel[]>;
  start(input: {
    readonly sessionId: string;
    readonly request: VoiceConversionStartRequest;
    readonly emit: (event: VoiceConversionEvent) => boolean;
  }): Promise<void>;
  stop(sessionId: string): Promise<void>;
  cancel(sessionId: string): Promise<void>;
  dispose?(): Promise<void> | void;
}

export interface VoiceConversionIpcHostOptions {
  readonly ipcMain: {
    handle(channel: string, handler: (event: VoiceConversionIpcMainEvent, payload?: unknown) => unknown): void;
    removeHandler(channel: string): void;
  };
  readonly engine: VoiceConversionEngineAdapter;
  readonly isTrustedSender: (event: VoiceConversionIpcMainEvent) => boolean;
  readonly approvedModelIds: Set<string>;
  /** Required in product hosts to persist explicit model-rights and source-voice consent. */
  readonly modelLibrary?: LocalVoiceModelLibrary;
  readonly armMicrophone?: (event: VoiceConversionIpcMainEvent) => Promise<boolean> | boolean;
  readonly createSessionId?: () => string;
}

export interface VoiceConversionIpcHost {
  ownerDestroyed(webContentsId: number): Promise<void>;
  ownerNavigated(webContentsId: number): Promise<void>;
  dispose(): Promise<void>;
}

export declare function registerVoiceConversionIpcHost(
  options: VoiceConversionIpcHostOptions
): VoiceConversionIpcHost;

export { VOICE_CONVERSION_IPC } from "./channels";
