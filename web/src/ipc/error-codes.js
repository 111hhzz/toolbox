/**
 * Stable IPC error codes. Must stay in sync with
 * crates/core-model/src/error.rs (IpcErrorCode::as_str).
 */
export const IpcErrorCode = Object.freeze({
  InvalidRequest: 'INVALID_REQUEST',
  InvalidArgument: 'INVALID_ARGUMENT',
  UnknownTool: 'UNKNOWN_TOOL',
  ManifestParseError: 'MANIFEST_PARSE_ERROR',
  MissingField: 'MISSING_FIELD',
  UnknownExecution: 'UNKNOWN_EXECUTION',
  DuplicateToolId: 'DUPLICATE_TOOL_ID',
  DuplicateTrigger: 'DUPLICATE_TRIGGER',
  Timeout: 'TIMEOUT',
  Cancelled: 'CANCELLED',
  HandlerFailed: 'HANDLER_FAILED',
  NotFound: 'NOT_FOUND',
  IoError: 'IO_ERROR',
  ConfigError: 'CONFIG_ERROR',
  InternalError: 'INTERNAL_ERROR',
});

/** Convert an unknown thrown value / IPC error into `{ code, message }`. */
export function normalizeIpcError(error, fallbackCode = IpcErrorCode.InternalError) {
  if (error && typeof error === 'object') {
    const code = typeof error.code === 'string' && error.code.length > 0 ? error.code : fallbackCode;
    const message =
      typeof error.message === 'string' && error.message.length > 0
        ? error.message
        : 'Unknown IPC error';
    return { code, message };
  }
  return {
    code: fallbackCode,
    message: error === undefined || error === null ? 'Unknown IPC error' : String(error),
  };
}

/** Convert a Channel<&[u8]> payload into a Uint8Array. */
export function toBytes(payload) {
  if (payload instanceof Uint8Array) {
    return payload;
  }
  if (payload instanceof ArrayBuffer) {
    return new Uint8Array(payload);
  }
  if (ArrayBuffer.isView(payload)) {
    return new Uint8Array(payload.buffer, payload.byteOffset, payload.byteLength);
  }
  if (Array.isArray(payload)) {
    return Uint8Array.from(payload);
  }
  throw new TypeError('Unsupported channel payload; expected raw bytes');
}
