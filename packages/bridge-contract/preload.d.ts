import type { BrightdeskDictationBridgeV1, DictationEvent } from "./index";

export interface DictationPreloadOptions {
  readonly contextBridge: {
    exposeInMainWorld(name: "brightdeskDictation", api: BrightdeskDictationBridgeV1): void;
  };
  readonly ipcRenderer: {
    invoke(channel: string, ...args: unknown[]): Promise<unknown>;
    on(channel: string, listener: (event: unknown, payload: DictationEvent) => void): void;
    removeListener(channel: string, listener: (event: unknown, payload: DictationEvent) => void): void;
  };
  readonly approvedLanguageTags: ReadonlySet<string>;
}

export declare function exposeDictationBridge(options: DictationPreloadOptions): BrightdeskDictationBridgeV1;
export { DICTATION_IPC } from "./channels";
