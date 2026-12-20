import type { DictationEvent, DictationInputDevice, DictationStartRequest } from "./index";

export interface DictationIpcMainEvent {
  readonly sender: {
    readonly id: number;
    isDestroyed?(): boolean;
    send(channel: string, event: DictationEvent): void;
  };
  readonly senderFrame?: {
    readonly url?: string;
    /** Null for the top-level frame. Electron has no isMainFrame property here. */
    readonly parent: object | null;
  } | null;
}

export interface DictationEngineAdapter {
  listInputDevices(): Promise<readonly DictationInputDevice[]>;
  start(input: {
    readonly sessionId: string;
    readonly request: DictationStartRequest;
    readonly emit: (event: DictationEvent) => boolean;
  }): Promise<void>;
  stop(sessionId: string): Promise<void>;
  cancel(sessionId: string): Promise<void>;
  dispose?(): Promise<void> | void;
}

export interface DictationIpcHostOptions {
  readonly ipcMain: {
    handle(channel: string, handler: (event: DictationIpcMainEvent, payload?: unknown) => unknown): void;
    removeHandler(channel: string): void;
  };
  readonly engine: DictationEngineAdapter;
  readonly isTrustedSender: (event: DictationIpcMainEvent) => boolean;
  readonly approvedLanguageTags: Set<string>;
  readonly createSessionId?: () => string;
}

export interface DictationIpcHost {
  ownerDestroyed(webContentsId: number): Promise<void>;
  ownerNavigated(webContentsId: number): Promise<void>;
  dispose(): Promise<void>;
}

export declare function registerDictationIpcHost(options: DictationIpcHostOptions): DictationIpcHost;
export { DICTATION_IPC } from "./channels";
