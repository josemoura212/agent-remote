import { useEffect, useState, type RefObject } from 'react';
import { flushSync } from 'react-dom';
import { openStream } from '../../api/stream';
import type { StreamEvent } from '../../api/types';
import { isCurrent } from '../../app/navigation';
import { nearBottom, scrollToEnd } from '../../lib/scroll';
import { confirmOutgoing } from './outbox';
import { applyEvent, copyTranscript, emptyTranscript, hasContent, holdApprovals, type Transcript } from './transcriptModel';

const REPLAY_QUIET_MS = 250;
const REPLAY_MAX_MS = 3000;
const QUIET_EVENTS = ['reset', 'permission_resolved'];

interface Options {
  path: string;
  sessionId: string;
  view: number;
  mainRef: RefObject<HTMLElement | null>;
  onStatus: (status: string) => void;
}

interface Shown {
  generation: number;
  transcript: Transcript;
}

// On reconnect the replay is built off screen and swapped in at once, when the events stop.
export function useTranscript({ path, sessionId, view, mainRef, onStatus }: Options) {
  const [shown, setShown] = useState<Shown>(() => ({ generation: 0, transcript: emptyTranscript() }));

  useEffect(function followStream() {
    let live = emptyTranscript();
    let generation = 0;
    let buffer: Transcript | null = null;
    let started = 0;
    let quiet: number | undefined;
    let changed = false;
    let scrolls = false;

    // flushSync: scroll is measured before and applied after, with the DOM already updated.
    function commit() {
      const next = { generation, transcript: copyTranscript(live) };
      flushSync(() => setShown(next));
    }

    // One commit per stream read: one per event redraws the screen thousands of times during replay.
    function flush() {
      if (!changed) return;
      const follow = scrolls && nearBottom();
      changed = false;
      scrolls = false;
      commit();
      if (follow) scrollToEnd();
    }

    function swap() {
      const main = mainRef.current;
      if (!isCurrent(view) || !buffer || !main) return;
      const follow = nearBottom();
      const top = window.scrollY;
      const opened = [...main.querySelectorAll<HTMLElement>('.tools[open] .call:first-child')].map(call => call.dataset.tool!);
      generation += 1;
      live = buffer;
      buffer = null;
      holdApprovals(live);
      commit();
      for (const id of opened) {
        const group = main.querySelector(`[data-tool="${CSS.escape(id)}"]`)?.closest<HTMLDetailsElement>('.tools');
        if (group) group.open = true;
      }
      window.scrollTo(0, follow ? document.body.scrollHeight : top);
    }

    function receive(event: StreamEvent) {
      if (event.type === 'user') confirmOutgoing(sessionId, event.text);
      else if (event.type === 'queue') event.items.forEach(text => confirmOutgoing(sessionId, text));
      if (event.type === 'reset' && hasContent(live)) {
        buffer = emptyTranscript();
        started = Date.now();
      } else if (event.type === 'status') {
        onStatus(event.status);
      } else if (buffer) {
        applyEvent(buffer, event);
      } else {
        applyEvent(live, event);
        changed = true;
        scrolls ||= !QUIET_EVENTS.includes(event.type);
      }
      if (!buffer) return;
      clearTimeout(quiet);
      quiet = setTimeout(swap, Math.max(0, Math.min(REPLAY_QUIET_MS, started + REPLAY_MAX_MS - Date.now())));
    }

    const stream = openStream(`${path}/events`, receive, { onRead: flush });
    return function leaveStream() {
      stream.close();
      clearTimeout(quiet);
    };
  }, [path, sessionId, view, mainRef, onStatus]);

  return shown;
}
