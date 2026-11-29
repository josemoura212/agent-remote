import { sessionPath } from '../../api/client';
import { openStream, type Stream } from '../../api/stream';
import type { Session, StreamEvent } from '../../api/types';
import { META_RETRY_MS } from '../../lib/constants';
import type { PendingEntry } from './waitingCards';

export function makeSessionWatchers(onChange: () => void) {
  const pending = new Map<string, PendingEntry>();
  const failed = new Set<string>();
  const watchers = new Map<string, Stream>();

  function forget(sessionId: string) {
    for (const [key, entry] of pending) {
      if (entry.sessionId === sessionId) pending.delete(key);
    }
  }

  function receive(id: string, event: StreamEvent) {
    failed.delete(id);
    const key = `${id}/${event.requestId}`;
    if (event.type === 'reset') forget(id);
    else if (event.type === 'permission_request') pending.set(key, { sessionId: id, requestId: event.requestId, name: event.name, args: event.args, input: event.input });
    else if (event.type === 'permission_resolved') pending.delete(key);
    // The end of a turn drops the requests in the daemon without announcing them one by one.
    else if (event.type === 'status' && ['idle', 'closed'].includes(event.status)) forget(id);
    else return;
    onChange();
  }

  function watch(id: string) {
    const stream: Stream = openStream(`${sessionPath(id)}/events`, event => receive(id, event), { onGiveUp: giveUp });
    watchers.set(id, stream);

    function giveUp() {
      stream.close();
      forget(id);
      failed.add(id);
      onChange();
      setTimeout(function allowRetry() {
        if (watchers.get(id) === stream) watchers.delete(id);
      }, META_RETRY_MS);
    }
  }

  function sync(sessions: Session[]) {
    const wanted = new Set(sessions.filter(item => item.status === 'waiting' && item.source === 'app').map(item => item.id));
    for (const id of wanted) {
      if (!watchers.has(id)) watch(id);
    }
    for (const [id, stream] of watchers) {
      if (wanted.has(id)) continue;
      stream.close();
      watchers.delete(id);
      failed.delete(id);
      forget(id);
    }
  }

  function close() {
    watchers.forEach(stream => stream.close());
    watchers.clear();
  }

  return { pending, failed, sync, close };
}
