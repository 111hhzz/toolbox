/**
 * Framework-free tool state store with loading / success / error states.
 *
 * - Initial overall status: "idle".
 * - `runBatch(requests)` sets every request to "loading" and overall status to
 *   "loading"; results update each request to "success" or "error".
 * - Overall status after completion is "success" iff every request succeeded,
 *   otherwise "error" (partial successes remain visible per request).
 * - A newer batch supersedes an older in-flight one (stale responses ignored).
 * - Transport/protocol failures mark all pending requests as "error".
 */
import { IpcErrorCode, normalizeIpcError } from '../ipc/error-codes.js';

function initialState() {
  return {
    status: 'idle',
    requests: {},
    order: [],
  };
}

function aggregateStatus(entries) {
  const list = Object.values(entries);
  if (list.length === 0) return 'success';
  return list.every((entry) => entry.status === 'success') ? 'success' : 'error';
}

function requestKey(request, index) {
  if (request && typeof request.id === 'string' && request.id.length > 0) {
    return request.id;
  }
  return `__request_${index}`;
}

/**
 * @param {ReturnType<import('../ipc/client.js').createIpcClient>} client
 */
export function createToolStore(client) {
  if (!client || typeof client.dispatchBatch !== 'function') {
    throw new TypeError('createToolStore requires an IPC client');
  }

  let state = initialState();
  const listeners = new Set();
  let batchSeq = 0;

  const emit = () => {
    const snapshot = state;
    for (const listener of listeners) {
      listener(snapshot);
    }
  };

  return {
    /** Current immutable snapshot. */
    getSnapshot() {
      return state;
    },

    /** Subscribe to state changes; returns an unsubscribe function. */
    subscribe(listener) {
      if (typeof listener !== 'function') {
        throw new TypeError('subscribe expects a function');
      }
      listeners.add(listener);
      return () => listeners.delete(listener);
    },

    /**
     * Execute a dispatch_batch and drive per-request + aggregate states.
     * Resolves with the updated snapshot; never rejects on tool/transport
     * errors (they become error state).
     */
    async runBatch(requests) {
      if (!Array.isArray(requests)) {
        throw new TypeError('runBatch expects an array of requests');
      }
      const token = ++batchSeq;
      const order = [];
      const entries = {};
      requests.forEach((request, index) => {
        const key = requestKey(request, index);
        order.push(key);
        entries[key] = {
          key,
          id: request?.id ?? null,
          toolId: request?.toolId ?? null,
          status: 'loading',
          output: undefined,
          error: null,
        };
      });

      state = { status: 'loading', requests: entries, order };
      emit();

      let results;
      try {
        const response = await client.dispatchBatch(requests);
        if (!response || !Array.isArray(response.results)) {
          throw new Error('malformed dispatch_batch response: missing results array');
        }
        results = response.results;
      } catch (err) {
        if (token !== batchSeq) return state;
        const ipcError = normalizeIpcError(err, IpcErrorCode.InternalError);
        const failed = {};
        for (const key of Object.keys(state.requests)) {
          failed[key] = {
            ...state.requests[key],
            status: 'error',
            output: undefined,
            error: ipcError,
          };
        }
        state = { ...state, status: 'error', requests: failed };
        emit();
        return state;
      }

      if (token !== batchSeq) return state;

      const used = new Set();
      const pickResult = (request, index, key) => {
        const keyId = entries[key].id;
        const direct = results[index];
        if (direct && !used.has(index) && direct.id === keyId) {
          used.add(index);
          return direct;
        }
        const fallbackIndex = results.findIndex((result, i) => !used.has(i) && result.id === keyId);
        if (fallbackIndex >= 0) {
          used.add(fallbackIndex);
          return results[fallbackIndex];
        }
        return null;
      };

      const nextEntries = {};
      requests.forEach((request, index) => {
        const key = order[index];
        const base = entries[key];
        const result = pickResult(request, index, key);
        if (!result) {
          nextEntries[key] = {
            ...base,
            status: 'error',
            output: undefined,
            error: {
              code: IpcErrorCode.InternalError,
              message: `missing result for request \`${base.id ?? key}\``,
            },
          };
          return;
        }
        if (result.status === 'ok') {
          nextEntries[key] = {
            ...base,
            toolId: result.toolId ?? base.toolId,
            status: 'success',
            output: result.output,
            error: null,
          };
        } else {
          nextEntries[key] = {
            ...base,
            toolId: result.toolId ?? base.toolId,
            status: 'error',
            output: undefined,
            error: normalizeIpcError(result.error, IpcErrorCode.HandlerFailed),
          };
        }
      });

      state = {
        status: aggregateStatus(nextEntries),
        requests: nextEntries,
        order,
      };
      emit();
      return state;
    },

    /** Ask the backend to cancel one in-flight request id. */
    async cancel(requestId) {
      if (typeof client.cancelRequest !== 'function') return false;
      try {
        return await client.cancelRequest(requestId);
      } catch {
        return false;
      }
    },

    /** Reset to idle and invalidate any in-flight batch response. */
    reset() {
      batchSeq += 1;
      state = initialState();
      emit();
      return state;
    },
  };
}
