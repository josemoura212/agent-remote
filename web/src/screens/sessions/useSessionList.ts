import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../../api/client';
import { rememberFolders } from '../../api/folders';
import { pollFailed } from '../../api/link';
import type { Session, SessionList } from '../../api/types';
import { startPolling } from '../../app/polling';
import { t } from '../../i18n';
import { POLL_MS } from '../../lib/constants';
import { ago } from '../../lib/format';
import { makeSessionWatchers } from './sessionWatchers';
import { makeCardPlacer, type AnsweredEntry, type WaitingCardModel } from './waitingCards';

export interface ListSnapshot {
  cards: WaitingCardModel[];
  open: Session[];
  closed: Session[];
}

export interface Answer {
  (key: string, sessionId: string, allow: boolean): void;
}

interface ListState {
  snapshot: ListSnapshot | null;
  error: Error | null;
  machine: string | null;
}

export function useSessionList(view: number) {
  const [state, setState] = useState<ListState>({ snapshot: null, error: null, machine: null });
  const answerRef = useRef<Answer>(undefined);
  const answer = useCallback<Answer>((key, sessionId, allow) => answerRef.current?.(key, sessionId, allow), []);

  useEffect(function loadList() {
    const answered = new Map<string, AnsweredEntry>();
    const place = makeCardPlacer();
    const watchers = makeSessionWatchers(draw);
    let data: SessionList | null = null;
    let signature = '';
    let alive = () => true;

    function draw() {
      if (!data || !alive()) return;
      const sessions = data.sessions;
      const { pending, failed } = watchers;
      const next = JSON.stringify([sessions.map(item => [item.id, item.name, item.status, item.pane, item.source, item.kind, ago(item.updatedAt)]), [...pending.keys()], [...answered], [...failed]]);
      if (next === signature) return;
      signature = next;
      const justAnswered = new Set([...answered.values()].map(entry => entry.sessionId));
      const waiting = sessions.filter(item => item.status === 'waiting' || justAnswered.has(item.id));
      const open = sessions.filter(item => !waiting.includes(item) && item.status !== 'closed');
      const closed = sessions.filter(item => item.status === 'closed' && !waiting.includes(item));
      const snapshot = { cards: place(waiting, { pending, answered, failed }), open, closed };
      setState(current => ({ ...current, snapshot, error: null }));
    }

    function done(key: string, sessionId: string, allow: boolean) {
      watchers.pending.delete(key);
      answered.set(key, { sessionId, result: allow ? t('approval.allowed') : t('approval.denied') });
      draw();
      setTimeout(function dismissAnswer() {
        answered.delete(key);
        draw();
      }, 4000);
    }
    answerRef.current = done;

    const stop = startPolling({
      view,
      delay: POLL_MS,
      async work(isAlive) {
        alive = isAlive;
        try {
          const fresh = await api<SessionList>('/api/sessions');
          if (!isAlive()) return;
          data = fresh;
          rememberFolders(fresh.folders);
          setState(current => (current.machine === fresh.machine ? current : { ...current, machine: fresh.machine }));
          watchers.sync(fresh.sessions);
          draw();
        } catch (error) {
          if (!isAlive()) return;
          if (!data) setState(current => (current.error ? current : { ...current, error: error as Error }));
          pollFailed(error);
        }
      },
    });

    return function leaveList() {
      stop();
      watchers.close();
    };
  }, [view]);

  return { ...state, answer };
}
