import { ApprovalCard } from '../../approvals/ApprovalCard';
import { DecisionButtons, decisionUrl } from '../../approvals/DecisionButtons';
import { question } from '../../approvals/visible';
import { t } from '../../i18n';
import type { Answer } from './useSessionList';
import type { WaitingCardModel } from './waitingCards';

const LINK = 'grid h-12 place-items-center rounded-14 border border-ask-button text-15 font-medium text-paper';

interface WaitingCardProps {
  card: WaitingCardModel;
  onAnswer: Answer;
}

export function WaitingCard({ card, onAnswer }: WaitingCardProps) {
  const { key, session, heading, meta, request, result, failed, heldUntil } = card;
  if (result !== undefined) return <ApprovalCard heading={heading} meta={meta} result={result} />;
  const hasQuestion = request?.name === 'AskUserQuestion' || (session.question && session.pane !== null);
  if (hasQuestion) {
    const open = <a className={LINK} href={`#/s/${encodeURIComponent(session.id)}`}>{t('question.open')}</a>;
    return <ApprovalCard heading={heading} meta={meta} text={t('question.waiting')} actions={open} />;
  }
  if (session.source !== 'app') {
    const link = session.pane === null ? null : <a className={LINK} href={`#/p/${session.pane}`}>{t('approval.openScreen')}</a>;
    const text = session.pane === null
      ? t('approval.computerOnly')
      : t('approval.useScreen');
    return <ApprovalCard heading={heading} meta={meta} text={text} actions={link} />;
  }
  if (!request) {
    return <ApprovalCard heading={heading} meta={meta} text={failed ? t('approval.openFailed') : t('approval.opening')} />;
  }
  return (
    <ApprovalCard heading={heading} meta={meta} text={question(request.name)} request={request}
      actions={<DecisionButtons url={decisionUrl(session.id, request.requestId)} heldUntil={heldUntil} onDone={allow => onAnswer(key, session.id, allow)} />} />
  );
}
