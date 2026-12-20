export interface VoiceManagerMainWindow {
  isDestroyed(): boolean;
  readonly webContents: {
    readonly id: number;
    isDestroyed?(): boolean;
  };
}

export interface VoiceManagerHostOptions {
  /** Electron main-process modules. */
  readonly electron: {
    readonly app: {
      getPath(name: "userData"): string;
      getAppPath(): string;
    };
    readonly BrowserWindow: new (options: Record<string, unknown>) => unknown;
    readonly ipcMain: {
      handle(channel: string, handler: (event: unknown, payload?: unknown) => unknown): void;
      removeHandler(channel: string): void;
    };
    readonly systemPreferences?: {
      askForMediaAccess(kind: "microphone"): Promise<boolean>;
    };
    readonly shell?: {
      openPath(path: string): Promise<string>;
    };
    readonly dialog?: {
      showOpenDialog(
        browserWindow: unknown,
        options: Readonly<Record<string, unknown>>
      ): Promise<{ canceled: boolean; filePaths: string[] }>;
    };
  };
  readonly productName?: string;
  readonly getMainWindow: () => VoiceManagerMainWindow | null;
  /** Override locations for development/test only. */
  readonly nativeHostPath?: string;
  readonly modelDirectoryPath?: string;
  readonly consentStorePath?: string;
  readonly environment?: Readonly<Record<string, string>>;
}

export interface VoiceManagerHost {
  readonly openChannel: string;
  dispose(): Promise<void>;
}

export declare function createVoiceManagerHost(options: VoiceManagerHostOptions): VoiceManagerHost;
export declare function nativeHostFilename(platform?: string): string;
export declare const OPEN_MANAGER_CHANNEL: string;
export declare const OPEN_MODELS_FOLDER_CHANNEL: string;
export declare const IMPORT_LOCAL_MODEL_CHANNEL: string;
