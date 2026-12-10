/**
 * Read the preferred system-language list through Electron's native OS bridge.
 *
 * Call this in the Electron main process after app.whenReady(). Electron uses
 * native Windows, macOS and Linux APIs for this ordered preference list.
 * No document content, microphone data or network service is accessed.
 *
 * Keep the returned BCP 47-like locale strings intact. The Rust core performs
 * structural BCP 47 validation and preserves specific language identity.
 */
export function readPreferredSystemLanguages(electronApp) {
  if (!electronApp || typeof electronApp !== "object") {
    throw new TypeError("An Electron app instance is required");
  }
  if (typeof electronApp.isReady !== "function" ||
      typeof electronApp.getPreferredSystemLanguages !== "function") {
    throw new TypeError(
      "Electron app must provide isReady and getPreferredSystemLanguages"
    );
  }
  if (!electronApp.isReady()) {
    throw new Error(
      "getPreferredSystemLanguages must be called after Electron is ready"
    );
  }

  const values = electronApp.getPreferredSystemLanguages();
  if (!Array.isArray(values)) {
    throw new TypeError("getPreferredSystemLanguages must return an array");
  }

  const languages = [];
  for (const value of values) {
    if (typeof value !== "string") {
      throw new TypeError(
        "getPreferredSystemLanguages must contain only strings"
      );
    }
    const trimmed = value.trim();
    if (trimmed.length > 0) languages.push(trimmed);
  }

  return {
    source: "electron",
    languages: Object.freeze(languages)
  };
}
