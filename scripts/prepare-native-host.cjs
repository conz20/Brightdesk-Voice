"use strict";

const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const crypto = require("node:crypto");
const { spawnSync } = require("node:child_process");

const ONE_DNN_COMMIT = "4db284662a37cf46401655b5ee99391d9de52c00";
const RVC_RUNTIME_COMMIT = "5ffc3637f27af1cf74f57394a81a1096106adc48";
const EXECUTABLE = "brightdesk-voice-native-host";

function run(program, args, options) {
  const result = spawnSync(program, args, {
    cwd: options.cwd,
    env: options.env,
    windowsHide: true,
    encoding: "utf8",
    stdio: "pipe"
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    const output = [result.stdout, result.stderr].filter(Boolean).join("\n");
    throw new Error(program + " failed (" + result.status + "): " + output.slice(-8000));
  }
  return result.stdout.trim();
}

function executableName(platform) {
  return platform === "win32" ? EXECUTABLE + ".exe" : EXECUTABLE;
}

function sha256(filePath) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(filePath));
  return hash.digest("hex");
}

function verifyExistingRuntimeStage({ destinationDirectory, platform, arch }) {
  if (typeof destinationDirectory !== "string" || !path.isAbsolute(destinationDirectory)) return null;
  if (!["win32", "linux", "darwin"].includes(platform)) return null;
  const expectedArch = platform === "darwin" ? "universal2" : arch;
  const manifestFile = path.join(destinationDirectory, "voice-runtime-manifest.json");
  try {
    if (!fs.existsSync(manifestFile)) return null;
    const manifest = JSON.parse(fs.readFileSync(manifestFile, "utf8"));
    if (manifest.version !== 1 ||
        manifest.runtimeRevision !== RVC_RUNTIME_COMMIT ||
        manifest.oneDNNRevision !== ONE_DNN_COMMIT ||
        manifest.platform !== platform ||
        manifest.arch !== expectedArch ||
        !Array.isArray(manifest.files) ||
        manifest.files.length < 4) return null;

    const names = new Set();
    for (const entry of manifest.files) {
      if (!entry || typeof entry.name !== "string" ||
          path.basename(entry.name) !== entry.name ||
          !/^[a-f0-9]{64}$/.test(entry.sha256) ||
          names.has(entry.name)) return null;
      names.add(entry.name);
      const filePath = path.join(destinationDirectory, entry.name);
      const stats = fs.lstatSync(filePath);
      if (!stats.isFile() || stats.isSymbolicLink() || stats.size <= 0 ||
          sha256(filePath) !== entry.sha256) return null;
      // Windows does not expose POSIX execute bits through stat.mode.
      // Only enforce this check when the build host itself has Unix modes.
      if (process.platform !== "win32" && platform !== "win32" &&
          entry.name === executableName(platform) && (stats.mode & 0o111) === 0) return null;
    }

    const executable = executableName(platform);
    if (!names.has(executable) ||
        !names.has("LICENSE-ONEDNN.txt") ||
        !names.has("THIRD-PARTY-PROGRAMS-ONEDNN.txt")) return null;
    const libraryPattern = platform === "win32"
      ? /^dnnl\.dll$/i
      : platform === "darwin"
        ? /^libdnnl.*\.dylib(?:\.\d+)*$/i
        : /^libdnnl.*\.so(?:\.\d+)*$/i;
    if (![...names].some(name => libraryPattern.test(name))) return null;
    if ([...names].some(name => /\.(?:vfr|vfrm|pth|onnx)$/i.test(name))) return null;

    return Object.freeze({
      destinationDirectory,
      executablePath: path.join(destinationDirectory, executable),
      manifestPath: manifestFile,
      manifest,
      reused: true
    });
  } catch {
    return null;
  }
}

function listRuntimeLibraries(sdkRoot, platform) {
  const directory = platform === "win32" ? path.join(sdkRoot, "bin") : path.join(sdkRoot, "lib");
  if (!fs.existsSync(directory)) throw new Error("oneDNN runtime directory is missing: " + directory);

  const pattern = platform === "win32"
    ? /^dnnl\.dll$/i
    : platform === "darwin"
      ? /^libdnnl.*\.dylib(?:\.\d+)*$/i
      : /^libdnnl\.so(?:\.\d+)*$/i;

  return fs.readdirSync(directory)
    .filter(name => pattern.test(name))
    .map(name => path.join(directory, name));
}

function runtimeLibraries(sdkRoot, platform) {
  const matches = listRuntimeLibraries(sdkRoot, platform);
  if (!matches.length) {
    const directory = platform === "win32" ? path.join(sdkRoot, "bin") : path.join(sdkRoot, "lib");
    throw new Error("The pinned oneDNN dynamic library is missing from " + directory);
  }
  return matches;
}

function verifySdk(sdkRoot, platform) {
  const header = path.join(sdkRoot, "include", "oneapi", "dnnl", "dnnl.hpp");
  if (!fs.existsSync(header)) throw new Error("oneDNN headers are missing from " + sdkRoot);
  if (platform === "win32" && !fs.existsSync(path.join(sdkRoot, "lib", "dnnl.lib"))) {
    throw new Error("The oneDNN import library lib/dnnl.lib is missing");
  }
  runtimeLibraries(sdkRoot, platform);
}

function copyFile(source, destination) {
  fs.mkdirSync(path.dirname(destination), { recursive: true });
  fs.copyFileSync(source, destination);
}

function rustTargets(platform, arch) {
  if (platform === "darwin") {
    return [
      "aarch64-apple-darwin",
      "x86_64-apple-darwin"
    ];
  }
  if (platform === "win32" && arch !== "x64") throw new Error("The Windows CPU runtime currently requires x64");
  if (platform === "linux" && arch !== "x64") throw new Error("The Linux CPU runtime currently requires x64");
  return [null];
}

function oneDnnCmakeArgs({
  platform,
  sourceDirectory,
  buildDirectory,
  sdkDirectory,
  targetArchitecture
}) {
  const args = [
    "-S", sourceDirectory,
    "-B", buildDirectory,
    "-DCMAKE_BUILD_TYPE=Release",
    "-DCMAKE_INSTALL_PREFIX=" + sdkDirectory,
    "-DDNNL_CPU_RUNTIME=THREADPOOL",
    "-DDNNL_GPU_RUNTIME=NONE",
    "-DONEDNN_BUILD_GRAPH=OFF",
    "-DDNNL_BUILD_TESTS=OFF",
    "-DDNNL_BUILD_EXAMPLES=OFF",
    "-DDNNL_BUILD_DOC=OFF",
    "-DDNNL_ENABLE_WORKLOAD=INFERENCE",
    "-DDNNL_ENABLE_JIT_PROFILING=OFF",
    "-DDNNL_ENABLE_ITT_TASKS=OFF",
    "-DCMAKE_VERBOSE_MAKEFILE=ON",
    "-DDNNL_ENABLE_PRIMITIVE=CONVOLUTION;DECONVOLUTION;MATMUL;INNER_PRODUCT;RNN;REORDER;ELTWISE;LAYER_NORMALIZATION;SOFTMAX"
  ];

  if (platform === "darwin") {
    const architecture = targetArchitecture === "arm64"
      ? "arm64"
      : targetArchitecture === "x64"
        ? "x86_64"
        : null;
    if (!architecture) throw new Error("Unsupported macOS oneDNN architecture: " + targetArchitecture);
    // Each SDK is compiled as one architecture only. CMake's cache type is
    // explicit so inherited universal2 settings cannot add the other slice.
    args.push("-DCMAKE_OSX_ARCHITECTURES:STRING=" + architecture);
    // oneDNN normally infers its implementation architecture from the
    // machine running CMake. On Apple Silicon that selects AARCH64 even
    // when producing the x86_64 universal slice. Pin oneDNN's own target
    // architecture independently for each SDK.
    args.push("-DDNNL_TARGET_ARCH=" + (targetArchitecture === "arm64" ? "AARCH64" : "X64"));
    // CMAKE_OSX_ARCHITECTURES alone is not sufficient for oneDNN's ARM
    // kernels when CMake probes an x86_64-hosted Apple Clang toolchain:
    // the compiler otherwise parses -march=armv8-a as an x86 CPU name.
    // Set the compiler target explicitly for both C and C++ compilation.
    // Use an Apple Clang-recognised Darwin triple. The shorter
    // "arm64-apple-macos" triple is not a reliable target triple and can
    // leave Apple Clang using its x86 host target for ARM oneDNN sources.
    const compilerTarget = architecture + "-apple-darwin";
    args.push("-DCMAKE_C_COMPILER_TARGET=" + compilerTarget);
    args.push("-DCMAKE_CXX_COMPILER_TARGET=" + compilerTarget);
    args.push("-DCMAKE_SYSTEM_PROCESSOR=" + architecture);
    if (targetArchitecture === "arm64") {
      // Keep the arm64 SDK portable across Intel-hosted and Apple-Silicon
      // macOS runners. Apple Clang chooses the target from
      // CMAKE_OSX_ARCHITECTURES; disable oneDNN host-tuned architecture flags.
      args.push("-DONEDNN_ARCH_OPT_FLAGS=");
    }
  } else if ((platform === "linux" || platform === "win32") && targetArchitecture === "x64") {
    args.push("-DDNNL_ENABLE_PRIMITIVE_CPU_ISA=AVX2");
  }

  return args;
}

function verifyVersionHash(sdkDirectory) {
  const versionHash = path.join(sdkDirectory, "include", "oneapi", "dnnl", "dnnl_version_hash.h");
  if (!fs.existsSync(versionHash) ||
      !fs.readFileSync(versionHash, "utf8").includes(ONE_DNN_COMMIT)) {
    throw new Error("Installed oneDNN SDK does not match the pinned source commit");
  }
}

function stripMacArchitectureFlags(value) {
  if (typeof value !== "string" || value.length === 0) return "";
  return value
    .replace(/(?:^|\s)-arch\s+(?:arm64|aarch64|x86_64|i386)(?=\s|$)/g, " ")
    .replace(/(?:^|\s)-(?:target)\s+[^\s]+/g, " ")
    .replace(/(?:^|\s)--target=[^\s]+/g, " ")
    .replace(/(?:^|\s)-(?:march|mcpu|mtune)=[^\s]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function macCompilerFlags(value, architecture) {
  if (architecture !== "arm64" && architecture !== "x64") {
    throw new Error("Unsupported macOS compiler architecture: " + architecture);
  }
  const targetArchitecture = architecture === "x64" ? "x86_64" : "arm64";
  const target = targetArchitecture + "-apple-darwin";
  const inheritedFlags = stripMacArchitectureFlags(value);
  return [
    inheritedFlags,
    "-target " + target,
    "-arch " + targetArchitecture
  ].filter(Boolean).join(" ");
}

function buildOneDnnSdk(platform, arch, environment) {
  const workspace = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-onednn-"));
  const sourceDirectory = path.join(workspace, "source");

  run("git", [
    "clone", "--depth", "1", "--branch", "v3.14.2",
    "https://github.com/uxlfoundation/oneDNN.git",
    sourceDirectory
  ], { cwd: workspace, env: environment });

  const revision = run("git", ["rev-parse", "HEAD"], {
    cwd: sourceDirectory,
    env: environment
  });
  if (revision !== ONE_DNN_COMMIT) {
    throw new Error("Pinned oneDNN source revision mismatch: " + revision);
  }

  const targetArchitectures = platform === "darwin"
    ? ["arm64", "x64"]
    : [arch];
  const sdkDirectories = {};

  for (const targetArchitecture of targetArchitectures) {
    const buildDirectory = path.join(workspace, "build-" + targetArchitecture);
    const sdkDirectory = path.join(workspace, "sdk-" + targetArchitecture);
    const cmakeArgs = oneDnnCmakeArgs({
      platform,
      sourceDirectory,
      buildDirectory,
      sdkDirectory,
      targetArchitecture
    });
    const architectureEnvironment = platform === "darwin"
      ? Object.assign({}, environment, {
          ARCHFLAGS: "",
          CFLAGS: macCompilerFlags(environment.CFLAGS, targetArchitecture),
          CXXFLAGS: macCompilerFlags(environment.CXXFLAGS, targetArchitecture),
          CPPFLAGS: macCompilerFlags(environment.CPPFLAGS, targetArchitecture),
          OBJCFLAGS: macCompilerFlags(environment.OBJCFLAGS, targetArchitecture),
          OBJCXXFLAGS: macCompilerFlags(environment.OBJCXXFLAGS, targetArchitecture),
          LDFLAGS: macCompilerFlags(environment.LDFLAGS, targetArchitecture)
        })
      : environment;

    run("cmake", cmakeArgs, { cwd: workspace, env: architectureEnvironment });
    if (platform === "darwin") {
      const cachePath = path.join(buildDirectory, "CMakeCache.txt");
      const cache = fs.readFileSync(cachePath, "utf8");
      const diagnostics = cache.split(/\\r?\\n/u).filter(line =>
        /^(CMAKE_(C|CXX)_COMPILER(:|_TARGET:)|CMAKE_OSX_ARCHITECTURES:|CMAKE_SYSTEM_PROCESSOR:|CMAKE_HOST_SYSTEM_PROCESSOR:|(?:ONEDNN|DNNL)_ARCH_OPT_FLAGS:)/u.test(line)
      );
      process.stdout.write("[Brightdesk Voice] macOS oneDNN target configuration (" + targetArchitecture + "):\\n" + diagnostics.join("\\n") + "\\n");
    }
    run("cmake", ["--build", buildDirectory, "--config", "Release", "--parallel", "2", "--verbose"], {
      cwd: workspace,
      env: architectureEnvironment
    });
    run("cmake", ["--install", buildDirectory, "--config", "Release"], {
      cwd: workspace,
      env: architectureEnvironment
    });

    verifyVersionHash(sdkDirectory);
    verifySdk(sdkDirectory, platform);

    if (platform === "darwin") {
      const lipoArchitecture = targetArchitecture === "arm64" ? "arm64" : "x86_64";
      for (const library of runtimeLibraries(sdkDirectory, platform)) {
        run("lipo", [library, "-verify_arch", lipoArchitecture], {
          cwd: workspace,
          env: environment
        });
      }
    }
    sdkDirectories[targetArchitecture] = sdkDirectory;
  }

  return platform === "darwin" ? sdkDirectories : sdkDirectories[arch];
}

function resolveSdkRoots(platform, sdkRoot) {
  if (platform !== "darwin") {
    if (typeof sdkRoot !== "string" || !path.isAbsolute(sdkRoot)) {
      throw new Error("The pinned oneDNN 3.14.2 THREADPOOL SDK could not be resolved");
    }
    return { native: sdkRoot };
  }

  if (typeof sdkRoot === "string") {
    if (!path.isAbsolute(sdkRoot)) {
      throw new Error("The pinned oneDNN 3.14.2 THREADPOOL SDK could not be resolved");
    }
    // A caller-supplied universal SDK may be used for both Rust target builds.
    return { arm64: sdkRoot, x64: sdkRoot };
  }

  if (!sdkRoot || typeof sdkRoot !== "object" ||
      ![sdkRoot.arm64, sdkRoot.x64].every(value => typeof value === "string" && path.isAbsolute(value))) {
    throw new Error("Separate arm64 and x86_64 oneDNN SDKs are required for a universal macOS build");
  }
  return { arm64: sdkRoot.arm64, x64: sdkRoot.x64 };
}

function stageMacUniversalLibraries(sdkRoots, destinationDirectory, packageRoot, environment, runCommand = run) {
  const armLibraries = listRuntimeLibraries(sdkRoots.arm64, "darwin");
  const x64Libraries = listRuntimeLibraries(sdkRoots.x64, "darwin");
  const byName = files => new Map(files.map(file => [path.basename(file), file]));
  const armByName = byName(armLibraries);
  const x64ByName = byName(x64Libraries);
  const armNames = [...armByName.keys()].sort();
  const x64Names = [...x64ByName.keys()].sort();

  if (armNames.length === 0 || armNames.join("\n") !== x64Names.join("\n")) {
    throw new Error("The arm64 and x86_64 oneDNN SDKs contain different dynamic libraries");
  }

  const staged = [];
  for (const name of armNames) {
    const destination = path.join(destinationDirectory, name);
    runCommand("lipo", [
      "-create",
      "-arch", "arm64", armByName.get(name),
      "-arch", "x86_64", x64ByName.get(name),
      "-output", destination
    ], { cwd: packageRoot, env: environment });
    runCommand("lipo", [destination, "-verify_arch", "arm64", "x86_64"], {
      cwd: packageRoot,
      env: environment
    });
    staged.push(destination);
  }
  return staged;
}

function prepareNativeHost(options = {}) {
  const platform = options.platform || process.platform;
  const arch = options.arch || process.arch;
  const environment = options.environment || process.env;
  let sdkRoot = options.sdkRoot || environment.VOCAL_CPU_ONEDNN_ROOT || environment.ONEDNN_ROOT;
  const destinationDirectory = options.destinationDirectory;
  if (typeof destinationDirectory !== "string" || !path.isAbsolute(destinationDirectory)) {
    throw new TypeError("destinationDirectory must be an absolute path");
  }
  if (!["win32", "linux", "darwin"].includes(platform)) {
    throw new Error("Brightdesk Voice CPU conversion is not supported on " + platform);
  }

  // electron-builder invokes beforePack once per macOS architecture when
  // creating a universal2 application. The Voice host and oneDNN libraries
  // are already lipo-combined universal binaries, so build and stage them
  // once, then reuse the hash-verified stage for the second architecture.
  // This prevents two different build manifests from entering the universal
  // merge as non-binary resources.
  if (!options.forceBuild) {
    const existingStage = verifyExistingRuntimeStage({
      destinationDirectory,
      platform,
      arch
    });
    if (existingStage) return existingStage;
  }

  if (!sdkRoot) sdkRoot = buildOneDnnSdk(platform, arch, environment);
  const sdkRoots = resolveSdkRoots(platform, sdkRoot);
  for (const root of Object.values(sdkRoots)) verifySdk(root, platform);

  const packageRoot = path.resolve(__dirname, "..");
  const nativeDirectory = path.join(packageRoot, "native-host");
  const manifestPath = path.join(nativeDirectory, "Cargo.toml");
  const lockPath = path.join(nativeDirectory, "Cargo.lock");
  if (!fs.existsSync(manifestPath)) throw new Error("Brightdesk Voice native-host Cargo.toml is missing");

  const targetDirectory = options.cargoTargetDirectory ||
    path.join(os.tmpdir(), "brightdesk-voice-native-" + process.pid + "-" + platform + "-" + arch);
  const defaultSdkRoot = platform === "darwin" ? sdkRoots.arm64 : sdkRoots.native;
  const cargoEnvironment = Object.assign({}, environment, {
    CARGO_TARGET_DIR: targetDirectory,
    VOCAL_CPU_ONEDNN_ROOT: defaultSdkRoot
  });
  if (platform === "linux") {
    cargoEnvironment.LD_LIBRARY_PATH = [
      path.join(sdkRoots.native, "lib"),
      environment.LD_LIBRARY_PATH || ""
    ].filter(Boolean).join(path.delimiter);
  }

  if (!fs.existsSync(lockPath)) {
    throw new Error("Brightdesk Voice native-host Cargo.lock is missing");
  }

  const targets = rustTargets(platform, arch);
  if (platform === "darwin") {
    run("rustup", ["target", "add", "aarch64-apple-darwin", "x86_64-apple-darwin"], {
      cwd: packageRoot,
      env: cargoEnvironment
    });
  }

  const binaries = [];
  for (const target of targets) {
    const targetSdkRoot = platform === "darwin"
      ? (target === "aarch64-apple-darwin" ? sdkRoots.arm64 : sdkRoots.x64)
      : sdkRoots.native;
    const targetEnvironment = Object.assign({}, cargoEnvironment, {
      VOCAL_CPU_ONEDNN_ROOT: targetSdkRoot
    });
    const args = [
      "build",
      "--manifest-path", manifestPath,
      "--features", "rvc-cpu",
      "--release",
      "--locked"
    ];
    if (target) args.push("--target", target);
    run("cargo", args, { cwd: packageRoot, env: targetEnvironment });

    const profileDirectory = target
      ? path.join(targetDirectory, target, "release")
      : path.join(targetDirectory, "release");
    const binaryPath = path.join(profileDirectory, executableName(platform));
    if (!fs.existsSync(binaryPath)) throw new Error("Native host build output is missing: " + binaryPath);
    binaries.push(binaryPath);
  }

  fs.mkdirSync(destinationDirectory, { recursive: true });
  const stagedBinary = path.join(destinationDirectory, executableName(platform));
  if (platform === "darwin") {
    run("lipo", [
      "-create",
      "-arch", "arm64", binaries[0],
      "-arch", "x86_64", binaries[1],
      "-output", stagedBinary
    ], { cwd: packageRoot, env: cargoEnvironment });
    run("lipo", [stagedBinary, "-verify_arch", "arm64", "x86_64"], {
      cwd: packageRoot,
      env: cargoEnvironment
    });
  } else {
    copyFile(binaries[0], stagedBinary);
  }

  const stagedFiles = [stagedBinary];
  if (platform === "darwin") {
    stagedFiles.push(...stageMacUniversalLibraries(
      sdkRoots,
      destinationDirectory,
      packageRoot,
      cargoEnvironment
    ));
  } else {
    for (const library of runtimeLibraries(sdkRoots.native, platform)) {
      const destination = path.join(destinationDirectory, path.basename(library));
      copyFile(library, destination);
      stagedFiles.push(destination);
    }
  }

  const license = path.join(packageRoot, "licenses", "ONEDNN-LICENSE.txt");
  if (!fs.existsSync(license)) {
    throw new Error("The pinned oneDNN Apache-2.0 licence must be included at " + license);
  }
  copyFile(license, path.join(destinationDirectory, "LICENSE-ONEDNN.txt"));
  stagedFiles.push(path.join(destinationDirectory, "LICENSE-ONEDNN.txt"));
  const thirdPartyNotices = path.join(packageRoot, "licenses", "ONEDNN-THIRD-PARTY-PROGRAMS.txt");
  if (!fs.existsSync(thirdPartyNotices)) {
    throw new Error("The pinned oneDNN third-party notices are required for packaging");
  }
  copyFile(thirdPartyNotices, path.join(destinationDirectory, "THIRD-PARTY-PROGRAMS-ONEDNN.txt"));
  stagedFiles.push(path.join(destinationDirectory, "THIRD-PARTY-PROGRAMS-ONEDNN.txt"));

  // Build time only: stage the pinned dictation runtime and model, each file checked against its
  // pinned hash. The installed product never downloads them, and the host checks them again.
  let dictation = { available: false, reason: "not staged" };
  if (options.dictation !== false) {
    const output = run(process.execPath, [
      path.join(__dirname, "prepare-dictation-pack.cjs"),
      destinationDirectory,
      platform,
      platform === "darwin" ? "universal2" : arch
    ], { cwd: packageRoot, env: environment });
    dictation = JSON.parse(output.split("\n").pop());
  }

  const manifest = {
    version: 1,
    runtimeRevision: RVC_RUNTIME_COMMIT,
    oneDNNRevision: ONE_DNN_COMMIT,
    platform: platform,
    arch: platform === "darwin" ? "universal2" : arch,
    files: stagedFiles.map(file => ({
      name: path.basename(file),
      sha256: sha256(file)
    })).sort((left, right) => left.name.localeCompare(right.name))
  };
  const manifestFile = path.join(destinationDirectory, "voice-runtime-manifest.json");
  fs.writeFileSync(manifestFile, JSON.stringify(manifest, null, 2) + "\n", { mode: 0o600 });
  return Object.freeze({
    destinationDirectory: destinationDirectory,
    executablePath: stagedBinary,
    manifestPath: manifestFile,
    manifest: manifest,
    dictation: Object.freeze(dictation)
  });
}

module.exports = {
  prepareNativeHost: prepareNativeHost,
  verifyExistingRuntimeStage: verifyExistingRuntimeStage,
  verifySdk: verifySdk,
  oneDnnCmakeArgs: oneDnnCmakeArgs,
  stripMacArchitectureFlags: stripMacArchitectureFlags,
  macCompilerFlags: macCompilerFlags,
  stageMacUniversalLibraries: stageMacUniversalLibraries,
  buildOneDnnSdk: buildOneDnnSdk,
  executableName: executableName,
  ONE_DNN_COMMIT: ONE_DNN_COMMIT,
  RVC_RUNTIME_COMMIT: RVC_RUNTIME_COMMIT
};
