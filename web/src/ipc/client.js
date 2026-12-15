/**
 * Frontend IPC client for `dispatch_batch` and raw-byte channel subscriptions.
 *
 * The client is transport-agnostic. A transport implements:
 *   - dispatchBatch(requests) -> Promise<{ results: ToolCallResponse[] }>
 *   - openChannel({ requestId, toolId }, { onData(bytes), onError(err), onClose() }) -> { close() }
 *   - cancelRequest?(requestId) -> Promise<boolean>
 *
 * Tauri wiring lives in `createTauriTransport`; tests/dev use
 * `createMockTransport` from `./mock-transport.js`.
 */
import { IpcErrorCode, normalizeIpcError, toBytes } from './error-codes.js';

export { IpcErrorCode, normalizeIpcError, toBytes };

export const DEFAULT_COMMANDS = Object.freeze({
  dispatchBatch: 'dispatch_batch',
  subscribeChannel: 'subscribe_channel',
  cancelRequest: 'cancel_request',
});

/**
 * Wrap a Tauri 2 style `invoke` and `Channel` constructor.
 *
 * `Channel` is expected to behave like Tauri's `ipc::Channel`: assign
 * `channel.onmessage` / `channel.onclose`, pass the channel as a command
 * argument. Command names are overridable because the Tauri shell (Windows
 * side) owns the final command registration.
 */
export function createTauriTransport({ invoke, Channel, commands = {} } = {}) {
  if (typeof invoke !== 'function') {
    throw new TypeError('createTauriTransport requires an invoke function');
  }
  if (typeof Channel !== 'function') {
    throw new TypeError('createTauriTransport requires a Channel constructor');
  }
  const cmd = { ...DEFAULT_COMMANDS, ...commands };

  return {
    async dispatchBatch(requests) {
      return invoke(cmd.dispatchBatch, { requests });
    },

    openChannel(options = {}, callbacks = {}) {
      const channel = new Channel();
      channel.onmessage = (message) => {
        try {
          callbacks.onData?.(toBytes(message));
        } catch (err) {
          callbacks.onError?.(err);
        }
      };
      channel.onclose = () => {
        callbacks.onClose?.();
      };
      // TODO(Hy4/Windows): confirm subscribe command argument names and
      // Channel<&[u8]> payload type in real WebView2.
      Promise.resolve(
        invoke(cmd.subscribeChannel, {
          requestId: options.requestId,
          toolId: options.toolId,
          channel,
        }),
      ).catch((err) => {
        callbacks.onError?.(err);
      });

      return {
        channel,
        close() {
          channel.onmessage = null;
          channel.onclose = null;
          if (typeof channel.close === 'function') {
            channel.close();
          }
        },
      };
    },

    async cancelRequest(requestId) {
      return invoke(cmd.cancelRequest, { requestId });
    },
  };
}

/**
 * Build the default transport from Tauri 2's injected global API.
 * Throws a clear error outside a Tauri WebView.
 */
export function createDefaultTransport(commands = {}) {
  const api = typeof window !== 'undefined' ? window.__TAURI__ : undefined;
  const invoke = api?.core?.invoke ?? api?.tauri?.invoke;
  const Channel = api?.core?.Channel ?? api?.tauri?.Channel;
  if (typeof invoke !== 'function' || typeof Channel !== 'function') {
    throw new Error('Tauri global API is unavailable; pass an explicit transport instead');
  }
  return createTauriTransport({ invoke, Channel, commands });
}

/**
 * Create the IPC client.
 * @param {{ transport: object }} options
 */
export function createIpcClient({ transport } = {}) {
  if (!transport || typeof transport.dispatchBatch !== 'function') {
    throw new TypeError('createIpcClient requires a transport with dispatchBatch');
  }

  return {
    /** Send multiple tool calls in one IPC round-trip. */
    async dispatchBatch(requests) {
      if (!Array.isArray(requests)) {
        throw new TypeError('dispatchBatch expects an array of requests');
      }
      return transport.dispatchBatch(requests);
    },

    /**
     * Subscribe to a raw-byte channel.
     * Returns `{ channel, unsubscribe() }`; `unsubscribe` detaches handlers and
     * closes the underlying channel.
     */
    subscribeChannel(options = {}, callbacks = {}) {
      if (typeof transport.openChannel !== 'function') {
        throw new Error('transport does not support channel subscriptions');
      }
      const handlers = {
        onData: (bytes) => callbacks.onData?.(toBytes(bytes)),
        onError: (err) => callbacks.onError?.(normalizeIpcError(err, IpcErrorCode.IoError)),
        onClose: () => callbacks.onClose?.(),
      };
      const handle = transport.openChannel(options, handlers);
      let closed = false;
      const close = () => {
        if (closed) return;
        closed = true;
        handle.closed = true;
        handle.close?.();
      };
      return { channel: handle.channel ?? null, close, unsubscribe: close };
    },

    /** Best-effort cancellation of an in-flight request id. */
    async cancelRequest(requestId) {
      if (typeof requestId !== 'string' || requestId.length === 0) {
        throw new TypeError('cancelRequest expects a non-empty requestId');
      }
      if (typeof transport.cancelRequest !== 'function') {
        return false;
      }
      return Boolean(await transport.cancelRequest(requestId));
    },
  };
}
