import { createStore } from './store';

export interface Notice {
  text: string;
  kind: 'error' | 'info' | undefined;
  hidden: boolean;
}

export const noticeStore = createStore<Notice>({ text: '', kind: undefined, hidden: true });
let noticeTimer: number | undefined;

export function notify(text: string, kind: 'error' | 'info') {
  noticeStore.set({ text, kind, hidden: false });
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => noticeStore.set({ ...noticeStore.get(), hidden: true }), 4500);
}

export function warn(text: string) {
  notify(text, 'error');
}

export function warnError(error: unknown) {
  warn((error as Error).message);
}
