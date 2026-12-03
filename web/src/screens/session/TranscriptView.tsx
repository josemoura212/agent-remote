import { memo, useState } from 'react';
import { api } from '../../api/client';
import { ApprovalCard } from '../../approvals/ApprovalCard';
import { QuestionCard, answersOf, parseQuestions } from '../../approvals/QuestionCard';
import type { Picked } from '../../approvals/QuestionCard';
import { DecisionButtons, decisionUrl } from '../../approvals/DecisionButtons';
import { question } from '../../approvals/visible';
import { t } from '../../i18n';
import { ToolGroup } from './ToolGroup';
import { useOutgoing } from './outbox';
import { openQuestion } from './transcriptModel';
import type { Item, Transcript } from './transcriptModel';

const BUBBLE = 'msg rounded-t-20 rounded-br-6 rounded-bl-20 px-4 py-3 text-16 leading-[23px] wrap-anywhere whitespace-pre-wrap self-end';

const ROLES: Record<string, string> = {
  user: `${BUBBLE} bg-raised`,
  assistant: 'msg overflow-x-auto text-16 leading-[25px] wrap-anywhere',
  error: 'msg text-16 leading-[25px] wrap-anywhere whitespace-pre-wrap text-bad',
};

type Delivery = 'sending' | 'sent' | 'delivered' | 'read';

const TIME = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' });

function Ticks({ delivery }: { delivery: Delivery }) {
  if (delivery === 'sending') {
    return (
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
        <circle cx="8" cy="8" r="6" />
        <path d="M8 5v3l2 1.5" strokeLinecap="round" />
      </svg>
    );
  }
  const double = delivery !== 'sent';
  return (
    <svg width="17" height="12" viewBox="0 0 17 12" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round"
      className={delivery === 'read' ? 'text-accent' : undefined} aria-hidden="true">
      <path d="M1 6.5l3.2 3.2L10.5 2.5" />
      {double ? <path d="M6.5 9.7l.2.2L13.5 2.5" /> : null}
    </svg>
  );
}

function Stamp({ at, delivery }: { at?: number; delivery: Delivery }) {
  return (
    <small className="float-right mt-1.5 ml-3 inline-flex translate-y-1 items-center gap-1 text-12 leading-4 text-muted" aria-label={t(`chat.${delivery}`)}>
      {at === undefined ? null : TIME.format(at)}
      <Ticks delivery={delivery} />
    </small>
  );
}

const ItemView = memo(function ItemView({ item, sessionId, isRead }: { item: Item; sessionId: string; isRead: boolean }) {
  if (item.kind === 'tools') return <ToolGroup group={item} />;
  if (item.kind === 'note') return <div className="msg text-13 wrap-anywhere text-muted">{item.text}</div>;
  if (item.kind === 'message' && item.role === 'user') {
    return (
      <div className={ROLES.user}>
        {item.body}
        <Stamp at={item.at} delivery={isRead ? 'read' : 'delivered'} />
      </div>
    );
  }
  if (item.kind === 'message') return <div className={ROLES[item.role] ?? 'msg wrap-anywhere'}>{item.body}</div>;
  const { request, heldUntil } = item;
  const questions = request.name === 'AskUserQuestion' ? parseQuestions(request.args) : null;
  if (questions) {
    const url = decisionUrl(sessionId, request.requestId);
    return (
      <QuestionCard questions={questions} onSubmit={picks => api(url, 'POST', { allow: true, answers: answersOf(questions, picks) })}
        onDismiss={() => api(url, 'POST', { allow: false })} />
    );
  }
  return (
    <ApprovalCard heading={t('approval.title')} meta={t('approval.waiting')} text={question(request.name)} request={request}
      actions={<DecisionButtons url={decisionUrl(sessionId, request.requestId)} heldUntil={heldUntil} />} />
  );
});

// Claude has read a message once anything of its own follows it.
function lastReplyIndex(items: Item[]) {
  for (let index = items.length - 1; index >= 0; index -= 1) {
    const item = items[index];
    if (item.kind !== 'note' && !(item.kind === 'message' && item.role === 'user')) return index;
  }
  return -1;
}

function questionsOf(input: string) {
  try {
    return parseQuestions(JSON.parse(input));
  } catch {
    return null;
  }
}

function TerminalQuestion({ transcript, pane }: { transcript: Transcript; pane: number }) {
  const [answered, setAnswered] = useState<string | null>(null);
  const open = openQuestion(transcript);
  const questions = open ? questionsOf(open.input) : null;
  if (!open || !questions || answered === open.id) return null;
  const path = `/api/panes/${pane}`;

  async function submit(picks: Picked[]) {
    const body = questions?.map((item, index) => ({
      question: item.question,
      options: item.options.length,
      multi: Boolean(item.multiSelect),
      chosen: picks[index].chosen,
      other: picks[index].other,
    }));
    await api(`${path}/answers`, 'POST', { questions: body });
    setAnswered(open?.id ?? null);
  }

  async function dismiss() {
    await api(`${path}/key`, 'POST', { key: 'Escape' });
    setAnswered(open?.id ?? null);
  }

  return <QuestionCard key={open.id} questions={questions} onSubmit={submit} onDismiss={dismiss} />;
}

interface TranscriptViewProps {
  transcript: Transcript;
  sessionId: string;
  pane: number | null;
}

export function TranscriptView({ transcript, sessionId, pane }: TranscriptViewProps) {
  const { items, queue } = transcript;
  const outgoing = useOutgoing(sessionId);
  const replied = lastReplyIndex(items);
  return (
    <>
      {items.map((item, index) => <ItemView key={item.key} item={item} sessionId={sessionId} isRead={index < replied} />)}
      {pane === null ? null : <TerminalQuestion transcript={transcript} pane={pane} />}
      {outgoing.map(item => (
        <div key={`out-${item.id}`} className={`${ROLES.user} opacity-70`}>
          {item.text}
          <Stamp at={item.at} delivery={item.sent ? 'sent' : 'sending'} />
        </div>
      ))}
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
