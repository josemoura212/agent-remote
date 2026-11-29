import { offlineStore } from '../api/link';
import { t } from '../i18n';
import { localeStore } from '../i18n/locale';
import { noticeStore } from '../lib/notices';
import { useStore } from '../lib/store';

const NOTICE = 'fixed top-[calc(var(--safe-top)+8px)] right-3 left-3 z-50 mx-auto my-0 max-w-[calc(var(--container-col)-24px)] rounded-14 border bg-raised px-4 py-3 text-14';

const OFFLINE = 'pointer-events-none fixed bottom-[max(calc(var(--footer-h)+12px),calc(var(--safe-bottom)+16px))] left-1/2 z-9 -translate-x-1/2 rounded-22 border border-line3 bg-raised px-4 py-2.5 text-14 whitespace-nowrap text-warn in-[.has-tabs]:bottom-[calc(var(--safe-bottom)+92px)]';

export function Banners() {
  const notice = useStore(noticeStore);
  const offline = useStore(offlineStore);
  useStore(localeStore);
  return (
    <>
      <div id="notice" role="status" className={`${NOTICE} ${notice.kind === 'error' ? 'border-error-line text-bad' : 'border-line3'}`} hidden={notice.hidden}>{notice.text}</div>
      <div id="offline" role="status" className={OFFLINE} hidden={!offline}>{t('banner.offline')}</div>
    </>
  );
}
