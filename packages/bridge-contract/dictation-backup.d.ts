export interface BackupDictationOptions {
  readonly ipcMain: {
    handle(channel: string, listener: (...args: never[]) => unknown): void;
    removeHandler(channel: string): void;
  };
  /** The product's absolute resources folder (process.resourcesPath when packaged). */
  readonly resourcesPath: string;
  /** Must accept only the product's own trusted main window and origin. */
  readonly isTrustedSender: (event: unknown) => boolean;
  readonly platform?: NodeJS.Platform;
}

export interface BackupDictation {
  /** False when this copy carries no native host or dictation pack. */
  readonly available: boolean;
  ownerDestroyed(webContentsId: number): Promise<void>;
  ownerNavigated(webContentsId: number): Promise<void>;
  dispose(): Promise<void>;
}

export declare const BACKUP_LANGUAGE_TAGS: readonly string[];

export declare function backupDictationPaths(
  resourcesPath: string,
  platform?: NodeJS.Platform,
): { readonly executablePath: string; readonly dictationDirectory: string };

export declare function registerBackupDictation(
  options: BackupDictationOptions,
): BackupDictation;
