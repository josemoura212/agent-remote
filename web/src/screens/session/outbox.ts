import { createStore, useStore } from '../../lib/store';

// Covers the gap between the send and the transcript echo: the terminal session takes ~2 s to show it.
const GIVE_UP_MS = 60_000;

export interface Outgoing {
  id: number;
  sessionId: string;
  text: string;
  at: number;
  sent: boolean;
}

const store = createStore<Outgoing[]>([]);
let nextId = 0;

function update(fn: (list: Outgoing[]) => Outgoing[]) {
  store.set(fn(store.get()));
}

export function addOutgoing(sessionId: string, text: string) {
  nextId += 1;
  const id = nextId;
  update(list => [...list, { id, sessionId, text, at: Date.now(), sent: false }]);
  setTimeout(() => dropOutgoing(id), GIVE_UP_MS);
  return id;
}

export function markSent(id: number) {
  update(list => list.map(item => (item.id === id ? { ...item, sent: true } : item)));
}

export function dropOutgoing(id: number) {
  if (store.get().some(item => item.id === id)) update(list => list.filter(item => item.id !== id));
}

// The echo may carry the images marker before the text, so it is matched by ending.
export function confirmOutgoing(sessionId: string, echoed: string) {
  const shown = echoed.trim();
  const match = store.get().find(item => item.sessionId === sessionId && shown.endsWith(item.text.trim()));
  if (match) dropOutgoing(match.id);
}

export function useOutgoing(sessionId: string) {
  return useStore(store).filter(item => item.sessionId === sessionId);
}
