import { memo } from 'react';
import { ApprovalCard } from '../../approvals/ApprovalCard';
import { DecisionButtons, decisionUrl } from '../../approvals/DecisionButtons';
import { question } from '../../approvals/visible';
import { t } from '../../i18n';
import { ToolGroup } from './ToolGroup';
import type { Item, Transcript } from './transcriptModel';

const BUBBLE = 'msg rounded-t-20 rounded-br-6 rounded-bl-20 px-4 py-3 text-16 leading-[23px] wrap-anywhere whitespace-pre-wrap self-end';

const ROLES: Record<string, string> = {
  user: `${BUBBLE} bg-raised`,
  assistant: 'msg overflow-x-auto text-16 leading-[25px] wrap-anywhere',
  error: 'msg text-16 leading-[25px] wrap-anywhere whitespace-pre-wrap text-bad',
};

const ItemView = memo(function ItemView({ item, sessionId }: { item: Item; sessionId: string }) {
  if (item.kind === 'tools') return <ToolGroup group={item} />;
  if (item.kind === 'note') return <div className="msg text-13 wrap-anywhere text-muted">{item.text}</div>;
  if (item.kind === 'message') return <div className={ROLES[item.role] ?? 'msg wrap-anywhere'}>{item.body}</div>;
  const { request, heldUntil } = item;
  return (
    <ApprovalCard heading={t('approval.title')} meta={t('approval.waiting')} text={question(request.name)} request={request}
      actions={<DecisionButtons url={decisionUrl(sessionId, request.requestId)} heldUntil={heldUntil} />} />
  );
});

export function TranscriptView({ transcript, sessionId }: { transcript: Transcript; sessionId: string }) {
  const { items, queue } = transcript;
  return (
    <>
      {items.map(item => <ItemView key={item.key} item={item} sessionId={sessionId} />)}
      {queue.length ? (
        <div key="queue" className="flex flex-col gap-2 in-data-[status=idle]:hidden">
          {queue.map(function queued(text, index) {
            return (
              <div key={index} className={`${BUBBLE} max-w-[min(290px,85%)] border border-dashed border-line3 bg-transparent text-muted`}>
                {text}
                <small className="mt-1 block text-12 leading-4">{t('chat.queued')}</small>
              </div>
            );
          })}
        </div>
      ) : null}
    </>
  );
}
