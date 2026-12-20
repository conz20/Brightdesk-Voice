"use strict";

const TRAILING_CODE = /(?:^|:\s)([a-z]+(?:-[a-z]+)+)$/u;

/**
 * Recovers a known Brightdesk error code from an error that crossed Electron IPC.
 *
 * `ipcRenderer.invoke` rejects with "Error invoking remote method '<channel>':
 * Error: <code>" and drops `error.code`, so the code is read from the end of the
 * message. Only codes in `knownCodes` are returned; anything else is the fallback.
 */
function errorCodeFromIpc(error, knownCodes, fallback) {
  if (typeof error?.code === "string" && knownCodes.has(error.code)) return error.code;
  const message = typeof error?.message === "string" ? error.message : "";
  const code = TRAILING_CODE.exec(message)?.[1];
  return code !== undefined && knownCodes.has(code) ? code : fallback;
}

module.exports = { errorCodeFromIpc };
