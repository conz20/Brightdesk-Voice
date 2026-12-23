import type { DictationEvent } from "./index";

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
