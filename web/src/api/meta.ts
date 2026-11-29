import { META_RETRY_MS } from '../lib/constants';
import { api } from './client';
import type { Meta } from './types';

const EMPTY_META: Meta = { models: [], commands: [], agents: [] };

export interface MetaLoader {
  load: (force?: boolean) => Promise<Meta>;
  get: () => Meta;
}

export function makeMeta(path: string): MetaLoader {
  let value = EMPTY_META;
  let fetchedAt = 0;
  let pending: Promise<Meta> | null = null;

  async function read() {
    try {
      const data = await api<Partial<Meta>>(`${path}/meta`);
      value = { models: data.models ?? [], commands: data.commands ?? [], agents: data.agents ?? [] };
    } catch {
      value = EMPTY_META;
    }
    pending = null;
    return value;
  }

  // Callers during a fetch wait for it: returning the empty value right away left the menu without commands.
  function load(force?: boolean) {
    if (!force && pending) return pending;
    if (!force && Date.now() - fetchedAt < META_RETRY_MS) return Promise.resolve(value);
    fetchedAt = Date.now();
    pending = read();
    return pending;
  }
  return { load, get: () => value };
}

// null means "unknown": no button is pressed and any tap is sent.
export async function readUltracode(path: string): Promise<boolean | null> {
  const current = await api<{ ultracode?: boolean } | null>(`${path}/settings`).catch(() => null);
  return current?.ultracode ?? null;
}
