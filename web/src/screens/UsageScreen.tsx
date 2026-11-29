import { useEffect, useState } from 'react';
import { api } from '../api/client';
import { setLink, type OfflineError } from '../api/link';
import type { UsageLimit } from '../api/types';
import { startPolling } from '../app/polling';
import { Empty, Skeletons } from '../components/Placeholders';
import { Screen } from '../components/Screen';
import { formatPercent, t } from '../i18n';
import { limitName } from '../i18n/server';
import { POLL_MS } from '../lib/constants';
import { resetIn } from '../lib/format';

const USAGE_POLL_MS = 60000;
const LOW_LEFT_PERCENT = 25;

interface Usage {
  limits?: UsageLimit[];
  failed?: boolean;
}

function UsageCard({ limit }: { limit: UsageLimit }) {
  const left = Math.max(0, Math.min(100, Math.round(Number(limit.leftPercent))));
  return (
    <section className="mb-3 grid gap-2.5 rounded-22 bg-surface px-4.5 pt-4 pb-4.5">
      <div className="flex items-baseline justify-between">
        <h2 className="m-0 text-15 font-medium">{limitName(limit.name)}</h2>
        <span className="text-13 text-muted">{resetIn(limit.resetsAt)}</span>
      </div>
      <div className="flex items-baseline gap-1.5">
        <b className="text-40 leading-11 font-semibold tracking-[-1.4px]">{formatPercent(left)}</b>
        <span className="text-15 text-muted">{t('usage.left')}</span>
      </div>
      <div className="h-2.5 overflow-hidden rounded-5 bg-line2" role="progressbar" aria-label={limitName(limit.name)} aria-valuemin={0} aria-valuemax={100} aria-valuenow={left}>
        <i className={`block h-2.5 rounded-5 ${left <= LOW_LEFT_PERCENT ? 'bg-warn' : 'bg-accent'}`} style={{ width: `${left}%` }} />
      </div>
    </section>
  );
}

function UsageContent({ usage }: { usage: Usage }) {
  if (usage.failed) return <Empty text={t('usage.failed')} />;
  if (!usage.limits?.length) return <Empty text={t('usage.empty')} />;
  return usage.limits.map((limit, index) => <UsageCard key={index} limit={limit} />);
}

export function UsageScreen({ view }: { view: number }) {
  const [usage, setUsage] = useState<Usage | null>(null);

  useEffect(function pollUsage() {
    return startPolling({
      view,
      delay: USAGE_POLL_MS,
      async work(isAlive) {
        try {
          const data = await api<{ limits?: UsageLimit[] } | null>('/api/usage');
          if (!isAlive()) return;
          setUsage({ limits: (data?.limits ?? []).filter(limit => Number.isFinite(Number(limit.leftPercent))) });
        } catch (error) {
          if (!isAlive()) return;
          const offline = (error as OfflineError).offline;
          if (offline) setLink('api', false);
          setUsage({ failed: true });
          if (offline) return POLL_MS;
        }
      },
    });
  }, [view]);

  return (
    <Screen title={t('nav.usage')} tab="usage">
      {usage ? <UsageContent usage={usage} /> : <Skeletons count={3} />}
    </Screen>
  );
}
