import { warnError } from '../lib/notices';
import { isCurrent } from './navigation';

interface PollingOptions {
  view: number;
  delay: number;
  work: (isAlive: () => boolean) => Promise<number | void>;
  waitFirst?: boolean;
}

export function startPolling({ view, delay, work, waitFirst = false }: PollingOptions) {
  const here = location.hash;
  let timer: number | undefined;
  let stopped = false;

  // Pairing swaps the screen without changing the hash: without "view" the loop redraws the form and wipes the code.
  function isAlive() {
    return !stopped && location.hash === here && isCurrent(view);
  }

  function schedule(wait: number) {
    timer = setTimeout(() => tick().catch(warnError), wait);
  }

  async function tick() {
    let wait = delay;
    if (!document.hidden) wait = (await work(isAlive)) ?? delay;
    if (isAlive()) schedule(wait);
  }

  if (waitFirst) schedule(delay);
  else tick().catch(warnError);

  return function stop() {
    stopped = true;
    clearTimeout(timer);
  };
}
