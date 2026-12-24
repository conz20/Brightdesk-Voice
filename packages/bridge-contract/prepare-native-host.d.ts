/**
 * Build and stage the pinned Brightdesk Voice native host and its oneDNN runtime.
 * This helper performs local native compilation and must run in a platform SDK environment.
 */
export type NativeHostPlatform = "win32" | "linux" | "darwin";
export type NativeHostArchitecture = "x64" | "arm64";

export interface PrepareNativeHostOptions {
  readonly platform?: NativeHostPlatform;
  readonly arch?: NativeHostArchitecture;
  readonly environment?: Readonly<Record<string, string | undefined>>;
  /** Absolute path to a prebuilt, pinned oneDNN 3.14.2 THREADPOOL SDK. */
  readonly sdkRoot?: string;
  /** Absolute destination directory for the executable, runtime library and notices. */
  readonly destinationDirectory: string;
  /** Optional isolated Cargo target directory. */
  readonly cargoTargetDirectory?: string;
  /**
   * Stage the pinned offline dictation runtime and model in `dictation/` (default true).
   * They are downloaded at build time only and kept only if every file matches its pinned hash.
   */
  readonly dictation?: boolean;
}

export interface NativeHostStagedFile {
  readonly name: string;
  readonly sha256: string;
}

export interface NativeHostManifest {
  readonly version: 1;
  readonly runtimeRevision: string;
  readonly oneDNNRevision: string;
  readonly platform: NativeHostPlatform;
  readonly arch: NativeHostArchitecture;
  readonly files: readonly NativeHostStagedFile[];
}

export interface PrepareNativeHostResult {
  readonly destinationDirectory: string;
  readonly executablePath: string;
  readonly manifestPath: string;
  readonly manifest: NativeHostManifest;
  /** Whether this build carries dictation; `reason` says why not where it does not. */
  readonly dictation?: { readonly available: boolean; readonly reason?: string };
}

export declare function prepareNativeHost(
  options: PrepareNativeHostOptions
): Readonly<PrepareNativeHostResult>;

export declare function verifySdk(sdkRoot: string, platform: NativeHostPlatform): void;

export declare function buildOneDnnSdk(
  platform: NativeHostPlatform,
  arch: NativeHostArchitecture,
  environment?: Readonly<Record<string, string | undefined>>
): string;

export declare function executableName(platform: NativeHostPlatform): string;

export declare const ONE_DNN_COMMIT: string;
export declare const RVC_RUNTIME_COMMIT: string;
