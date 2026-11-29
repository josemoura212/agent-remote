import { showPairing } from '../app/navigation';
import { t } from '../i18n';
import { serverText } from '../i18n/server';
import { POLL_MS } from '../lib/constants';
import { warn, warnError } from '../lib/notices';
import { setLink } from './link';
import { authHeaders, clearToken } from './token';
import type { StreamEvent } from './types';

const STREAM_RETRY_MAX_MS = 30000;

export interface Stream {
  close: () => void;
  restart: () => void;
}

export interface StreamOptions {
  onGiveUp?: () => void;
  onRead?: () => void;
}

const streams = new Set<Stream>();

export function restartStreams() {
  streams.forEach(stream => stream.restart());
}

// The server sends "reset" at the start of every connection: reconnecting rebuilds the whole screen.
export function openStream(url: string, onEvent: (event: StreamEvent) => void, { onGiveUp, onRead }: StreamOptions = {}): Stream {
  const link = {};
  let closed = false;
  let controller: AbortController | null = null;
  let delay = POLL_MS;
  let wake: (() => void) | null = null;

  function dispatch(block: string) {
    const data = block.split(/\r?\n/).filter(line => line.startsWith('data:')).map(line => line.slice(5).replace(/^ /, '')).join('\n');
    if (!data) return;
    try {
      delay = POLL_MS;
      setLink(link, true);
      setLink('api', true);
      onEvent(JSON.parse(data));
    } catch (error) {
      warnError(error);
    }
  }

  async function read(body: ReadableStream<Uint8Array>) {
    const reader = body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return;
      buffer += decoder.decode(value, { stream: true });
      const blocks = buffer.split(/\r?\n\r?\n/);
      buffer = blocks.pop() ?? '';
      blocks.forEach(dispatch);
      onRead?.();
    }
  }

  function pause() {
    return new Promise<void>(function wait(resolve) {
      const pending = setTimeout(resolve, delay);
      wake = function wakeUp() {
        clearTimeout(pending);
        resolve();
      };
      delay = Math.min(delay * 2, STREAM_RETRY_MAX_MS);
    });
  }

  async function run() {
    while (!closed) {
      controller = new AbortController();
      try {
        const response = await fetch(url, { headers: authHeaders(), signal: controller.signal });
        if (response.status === 401) {
          clearToken();
          showPairing();
          return;
        }
        if (response.status >= 400 && response.status < 500 && ![408, 429].includes(response.status)) {
          const data = await response.json().catch(() => null);
          setLink(link, true);
          if (onGiveUp) onGiveUp();
          else warn(data?.error ? serverText(data.error) : t('error.status', { status: String(response.status) }));
          return;
        }
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        await read(response.body!);
      } catch {
        if (closed) return;
        // The abort from restart() is not an outage: without this the banner blinks on every return from background.
        if (!controller.signal.aborted) setLink(link, false);
      }
      if (!closed && !controller.signal.aborted) await pause();
    }
  }

  const stream: Stream = {
    close() {
      closed = true;
      streams.delete(stream);
      controller?.abort();
      wake?.();
      setLink(link, true);
    },
    restart() {
      delay = POLL_MS;
      controller?.abort();
      wake?.();
    },
  };
  streams.add(stream);
  run();
  return stream;
}
