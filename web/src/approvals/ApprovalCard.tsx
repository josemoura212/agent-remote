import type { ReactNode } from 'react';
import type { PermissionRequest } from '../api/types';
import { ASK_TEXT } from '../components/ui';
import { t } from '../i18n';
import { RequestView } from './RequestView';

interface ApprovalCardProps {
  heading: string;
  meta: string;
  text?: string;
  request?: PermissionRequest;
  result?: string;
  actions?: ReactNode;
}

export function ApprovalCard({ heading, meta, text, request, result, actions }: ApprovalCardProps) {
  return (
    <section className="mb-3 grid gap-3 rounded-22 border border-ask-line bg-ask p-4" aria-label={t('approval.waitingForYou')}>
      <div className="flex items-baseline justify-between gap-3">
        <span className="min-w-0 truncate text-18 font-semibold text-fg">{heading}</span>
        <span className="flex-none text-14 font-medium text-warn">{meta}</span>
      </div>
      {text ? <p className={ASK_TEXT}>{text}</p> : null}
      {request ? <RequestView request={request} /> : null}
      {result ? <div className="flex min-h-12 items-center text-15 text-ask-text">{result}</div> : null}
      {actions}
    </section>
  );
}
