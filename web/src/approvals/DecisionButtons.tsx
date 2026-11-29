import { useEffect, useState } from 'react';
import { api, sessionPath } from '../api/client';
import { t } from '../i18n';
import { warnError } from '../lib/notices';
import { createStore, useStore } from '../lib/store';

// Global on purpose: an answered request stays locked even if the screen is rebuilt.
const decidingStore = createStore<ReadonlySet<string>>(new Set());

function setDeciding(url: string, deciding: boolean) {
  const next = new Set(decidingStore.get());
  if (deciding) next.add(url);
  else next.delete(url);
  decidingStore.set(next);
}

export function decisionUrl(sessionId: string, requestId: string) {
  return `${sessionPath(sessionId)}/permissions/${encodeURIComponent(requestId)}`;
}

// A tap already on its way must not count on a button that just arrived at that spot.
// The lock comes from render, not from an effect: the button must already be born locked in its new spot.
function useHeld(heldUntil: number) {
  const [released, setReleased] = useState(() => (heldUntil <= Date.now() ? heldUntil : 0));
  useEffect(function releaseLater() {
    if (heldUntil <= released) return;
    const timer = setTimeout(() => setReleased(heldUntil), Math.max(0, heldUntil - Date.now()));
    return () => clearTimeout(timer);
  }, [heldUntil, released]);
  return heldUntil > released;
}

const DECISION = 'grid h-12 place-items-center rounded-14 text-15';

interface DecisionButtonsProps {
  url: string;
  heldUntil: number;
  onDone?: (allow: boolean) => void;
}

export function DecisionButtons({ url, heldUntil, onDone }: DecisionButtonsProps) {
  const deciding = useStore(decidingStore).has(url);
  const held = useHeld(heldUntil);

  async function decide(allow: boolean) {
    if (decidingStore.get().has(url)) return;
    setDeciding(url, true);
    try {
      await api(url, 'POST', { allow });
      onDone?.(allow);
    } catch (error) {
      setDeciding(url, false);
      warnError(error);
    }
  }

  return (
    <div className="grid grid-cols-[1fr_1.6fr] gap-2">
      <button className={`${DECISION} border border-ask-button text-paper`} type="button" disabled={deciding || held} onClick={() => decide(false)}>{t('approval.deny')}</button>
      <button className={`${DECISION} bg-warn font-semibold text-ink`} type="button" disabled={deciding || held} onClick={() => decide(true)}>{t('approval.allow')}</button>
    </div>
  );
}
