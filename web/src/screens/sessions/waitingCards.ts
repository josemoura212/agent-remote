import type { PermissionRequest, Session } from '../../api/types';
import { visible } from '../../approvals/visible';
import { t } from '../../i18n';
import { TAP_GUARD_MS } from '../../lib/constants';
import { ago } from '../../lib/format';

export interface PendingEntry extends PermissionRequest {
  sessionId: string;
}

export interface AnsweredEntry {
  sessionId: string;
  result: string;
}

export interface WaitingCardModel {
  key: string;
  session: Session;
  heading: string;
  meta: string;
  request?: PendingEntry;
  result?: string;
  failed: boolean;
  heldUntil: number;
}

interface Requests {
  pending: ReadonlyMap<string, PendingEntry>;
  answered: ReadonlyMap<string, AnsweredEntry>;
  failed: ReadonlySet<string>;
}

interface Placed {
  key: string;
  session: Session;
}

// One card per request, in arrival order: what is already on screen never changes content or gets overtaken.
export function makeCardPlacer() {
  const arrival = new Map<string, number>();
  const heldCards = new Map<string, number>();
  let placed = new Map<string, string>();

  return function place(sessions: Session[], { pending, answered, failed }: Requests): WaitingCardModel[] {
    const requests = new Map<string, PendingEntry | AnsweredEntry>([...pending, ...answered]);
    const cards: Placed[] = [];
    for (const session of sessions) {
      const own = [...requests].filter(([key, entry]) => entry.sessionId === session.id && (answered.has(key) || session.status === 'waiting'));
      for (const [key] of own) cards.push({ key, session });
      if (!own.length && session.status === 'waiting') cards.push({ key: session.id, session });
    }
    for (const { key } of cards) {
      if (!arrival.has(key)) arrival.set(key, arrival.size);
    }
    cards.sort((left, right) => arrival.get(left.key)! - arrival.get(right.key)!);

    const now = Date.now();
    const positions = new Map<string, string>();
    let above = '';
    const models = cards.map(function toModel({ key, session }): WaitingCardModel {
      // Any change in this card or above it can move it under the finger.
      above += `${key} ${answered.has(key)};`;
      positions.set(key, above);
      if (placed.get(key) !== above) heldCards.set(key, now + TAP_GUARD_MS);
      return {
        key,
        session,
        heading: visible(session.name ?? '?'),
        meta: t('approval.waitingSince', { ago: ago(session.updatedAt) }),
        request: pending.get(key),
        result: answered.get(key)?.result,
        failed: failed.has(session.id),
        heldUntil: heldCards.get(key)!,
      };
    });
    placed = positions;
    return models;
  };
}
