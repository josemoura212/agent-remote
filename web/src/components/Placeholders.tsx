import { reload } from '../app/navigation';
import { t } from '../i18n';
import { CTA } from './ui';

export const EMPTY_BOX = 'grid justify-items-center gap-3.5 px-5 py-16 text-center text-muted';

export const EMPTY_ACTION = `${CTA} h-12 w-auto px-6`;

export function Skeletons({ count = 4 }: { count?: number }) {
  return Array.from({ length: count }, (_, index) => <div key={index} className="mx-2 mt-0 mb-3 h-16 animate-pulse rounded-14 bg-surface motion-reduce:animate-none" />);
}

export function Failure({ error }: { error: Error }) {
  return (
    <div className={EMPTY_BOX}>
      <p className="m-0">{error.message}</p>
      <button className={EMPTY_ACTION} type="button" onClick={() => reload()}>{t('common.retry')}</button>
    </div>
  );
}

export function Empty({ text }: { text: string }) {
  return (
    <div className={EMPTY_BOX}>
      <p className="m-0">{text}</p>
    </div>
  );
}
