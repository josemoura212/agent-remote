import { useState } from 'react';
import { t } from '../i18n';
import { warnError } from '../lib/notices';

export interface QuestionOption {
  label: string;
  description?: string;
}

export interface Question {
  question: string;
  header?: string;
  options: QuestionOption[];
  multiSelect?: boolean;
}

// A question chosen on the phone: the option indexes picked, or the text typed under "Other".
export interface Picked {
  chosen: number[];
  other: string;
}

export type Answers = Record<string, string>;

export function parseQuestions(raw: unknown): Question[] | null {
  const list = (raw as { questions?: unknown } | null)?.questions;
  if (!Array.isArray(list) || !list.length) return null;
  const valid = list.every(item => typeof item?.question === 'string' && Array.isArray(item.options));
  return valid ? (list as Question[]) : null;
}

export function answersOf(questions: Question[], picks: Picked[]): Answers {
  const answers: Answers = {};
  questions.forEach((item, index) => {
    const pick = picks[index];
    const labels = pick.chosen.map(chosen => item.options[chosen].label);
    if (pick.other.trim()) labels.push(pick.other.trim());
    answers[item.question] = labels.join(', ');
  });
  return answers;
}

function isAnswered(pick: Picked) {
  return pick.chosen.length > 0 || pick.other.trim().length > 0;
}

const ROW = 'grid w-full gap-1 border-b border-ask-line py-3 text-left last:border-b-0';

interface QuestionCardProps {
  questions: Question[];
  onSubmit: (picks: Picked[]) => Promise<unknown>;
  onDismiss?: () => Promise<unknown>;
}

export function QuestionCard({ questions, onSubmit, onDismiss }: QuestionCardProps) {
  const [page, setPage] = useState(0);
  const [picks, setPicks] = useState<Picked[]>(() => questions.map(() => ({ chosen: [], other: '' })));
  const [busy, setBusy] = useState(false);
  const item = questions[page];
  const pick = picks[page];
  const isLast = page === questions.length - 1;

  function setPick(next: Picked) {
    setPicks(current => current.map((old, index) => (index === page ? next : old)));
  }

  function choose(index: number) {
    if (item.multiSelect) {
      const chosen = pick.chosen.includes(index) ? pick.chosen.filter(value => value !== index) : [...pick.chosen, index];
      setPick({ ...pick, chosen });
    } else {
      setPick({ chosen: [index], other: '' });
    }
  }

  async function run(work: () => Promise<unknown>) {
    setBusy(true);
    try {
      await work();
    } catch (error) {
      setBusy(false);
      warnError(error);
    }
  }

  function advance() {
    if (!isLast) setPage(page + 1);
    else void run(() => onSubmit(picks));
  }

  return (
    <section className="mb-3 grid gap-3 rounded-22 border border-ask-line bg-ask p-4" aria-label={t('approval.waitingForYou')}>
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-1 text-14 text-ask-text">
          <button className="grid size-9 place-items-center disabled:opacity-30" type="button" disabled={page === 0} onClick={() => setPage(page - 1)} aria-label={t('question.previous')}>‹</button>
          <span>{t('question.pageOf', { page: page + 1, total: questions.length })}</span>
          <button className="grid size-9 place-items-center disabled:opacity-30" type="button" disabled={isLast || !isAnswered(pick)} onClick={() => setPage(page + 1)} aria-label={t('question.next')}>›</button>
        </div>
        {onDismiss ? (
          <button className="grid size-9 place-items-center text-18 text-ask-text" type="button" disabled={busy} onClick={() => void run(onDismiss)} aria-label={t('question.dismiss')}>✕</button>
        ) : null}
      </div>
      <p className="text-18 leading-[25px] font-semibold text-paper">{item.question}</p>
      <div role={item.multiSelect ? 'group' : 'radiogroup'}>
        {item.options.map((option, index) => {
          const selected = pick.chosen.includes(index);
          return (
            <button key={option.label} className={ROW} type="button" role={item.multiSelect ? 'checkbox' : 'radio'} aria-checked={selected} onClick={() => choose(index)}>
              <span className={`text-16 font-medium ${selected ? 'text-warn' : 'text-paper'}`}>{selected ? '● ' : ''}{option.label}</span>
              {option.description ? <span className="text-14 leading-5 text-ask-text">{option.description}</span> : null}
            </button>
          );
        })}
        <input className="mt-2 h-11 w-full rounded-12 border border-ask-line bg-transparent px-3 text-16 text-paper outline-none placeholder:text-ask-text"
          placeholder={t('question.other')} value={pick.other}
          onChange={event => setPick({ chosen: item.multiSelect ? pick.chosen : [], other: event.target.value })} />
      </div>
      <button className="h-12 rounded-14 bg-warn text-15 font-semibold text-ink disabled:opacity-50" type="button" disabled={busy || !isAnswered(pick)} onClick={advance}>
        {isLast ? t('question.submit') : t('question.next')}
      </button>
    </section>
  );
}
