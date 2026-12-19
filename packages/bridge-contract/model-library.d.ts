import type { VoiceConversionModel } from "./conversion";

export interface LocalVoiceModel extends VoiceConversionModel {
  readonly approved: boolean;
  readonly approvedAt: string | null;
}

export interface LocalVoiceModelConsent {
  readonly modelId: string;
  readonly licenseConfirmed: true;
  readonly voicePermissionConfirmed: true;
}

export interface LocalVoiceModelLibrary {
  readonly approvedModelIds: Set<string>;
  list(): Promise<readonly LocalVoiceModel[]>;
  approve(command: LocalVoiceModelConsent): Promise<{ readonly modelId: string; readonly approved: true }>;
  revoke(modelId: string): Promise<{ readonly modelId: string; readonly approved: false }>;
}

export declare function createLocalVoiceModelLibrary(options: {
  readonly storagePath: string;
  readonly modelsProvider: () => Promise<readonly VoiceConversionModel[]>;
  readonly approvedModelIds: Set<string>;
}): LocalVoiceModelLibrary;
