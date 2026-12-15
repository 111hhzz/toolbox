/**
 * Mock transport for the IPC client (no Tauri/WebView2 required).
 *
 * Used by state-management smoke tests and local development.
 */
import { IpcErrorCode, normalizeIpcError, toBytes } from './error-codes.js';

/** Create a throwable tool error carrying a stable IPC code. */
export function toolError(code, message) {
  const err = new Error(message);
  err.code = code;
  return err;
}

async function runMockHandlers(requests, toolHandlers) {
  const results = await Promise.all(
    requests.map(async (request) => {
      const id = request?.id;
      const toolId = request?.toolId ?? request?.tool_id;
      const handler = Object.prototype.hasOwnProperty.call(toolHandlers, toolId)
        ? toolHandlers[toolId]
        : undefined;
      if (typeof handler !== 'function') {
        return {
          id,
          toolId,
          status: 'error',
          error: {
            code: IpcErrorCode.UnknownTool,
            message: `no mock handler for tool \`${String(toolId)}\``,
          },
        };
      }
      try {
        const output = await handler(request.args, request);
        const response = { id, toolId, status: 'ok' };
        if (output !== undefined && output !== null) {
          response.output = output;
        }
        return response;
      } catch (err) {
        return {
          id,
          toolId,
          status: 'error',
          error: normalizeIpcError(err, IpcErrorCode.HandlerFailed),
        };
      }
    }),
  );
  return { results };
}

/**
 * @param {object} [options]
 * @param {Record<string, (args: unknown, request: object) => unknown>} [options.handlers]
 * @param {(requestId: string) => boolean | Promise<boolean>} [options.cancelHandler]
 */
export function createMockTransport({ handlers = {}, cancelHandler } = {}) {
  const dispatchCalls = [];
  const cancelCalls = [];
  const openChannels = [];
  let dispatchImpl = null;
  let cancelImpl = cancelHandler ?? null;

  return {
    dispatchCalls,
    cancelCalls,
    openChannels,

    /** Replace dispatch behavior (e.g. to simulate transport failure). */
    setDispatchImpl(fn) {
      dispatchImpl = fn;
    },

    setCancelImpl(fn) {
      cancelImpl = fn;
    },

    async dispatchBatch(requests) {
      dispatchCalls.push(requests);
      if (dispatchImpl) {
        return dispatchImpl(requests);
      }
      return runMockHandlers(requests, handlers);
    },

    openChannel(options = {}, callbacks = {}) {
      const record = {
        options,
        callbacks,
        closed: false,
        emit(data) {
          if (!record.closed) callbacks.onData?.(toBytes(data));
        },
        emitError(err) {
          if (!record.closed) callbacks.onError?.(normalizeIpcError(err, IpcErrorCode.IoError));
        },
        closeFromBackend() {
          if (!record.closed) {
            record.closed = true;
            callbacks.onClose?.();
          }
        },
      };
      openChannels.push(record);
      return {
        channel: record,
        close() {
          record.closed = true;
        },
      };
    },

    async cancelRequest(requestId) {
      cancelCalls.push(requestId);
      if (cancelImpl) {
        return Boolean(await cancelImpl(requestId));
      }
      return true;
    },
  };
}
