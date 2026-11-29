import { createStore } from '../lib/store';

export type Route =
  | { name: 'pair' | 'list' | 'new' | 'usage' | 'settings' | 'devices' }
  | { name: 'session'; id: string }
  | { name: 'pane'; pane: number };

export interface Navigation {
  view: number;
  route: Route | null;
}

export const navigationStore = createStore<Navigation>({ view: 0, route: null });

// "view" changes immediately, before React re-renders: it is what invalidates the previous screen's work.
export function show(route: Route) {
  navigationStore.set({ view: navigationStore.get().view + 1, route });
}

export function showPairing() {
  show({ name: 'pair' });
}

export function reload() {
  const { route } = navigationStore.get();
  if (route) show(route);
}

export function currentView() {
  return navigationStore.get().view;
}

export function isCurrent(view: number) {
  return currentView() === view;
}
