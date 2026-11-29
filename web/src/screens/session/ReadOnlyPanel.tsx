import type { Session } from '../../api/types';
import { CodeBlock } from '../../components/CodeBlock';
import { CTA, DETAILS, SUMMARY } from '../../components/ui';
import { t } from '../../i18n';
import { quote } from '../../lib/format';
import { TakeoverButton } from './TakeoverButton';

export function ReadOnlyPanel({ session }: { session: Session }) {
  const name = (session.name ?? 'claude').replace(/[^A-Za-z0-9_-]/g, '-');
  const command = `cd ${quote(session.cwd)} && agent-remote init ${name}`;
  const resume = `claude --resume ${session.id}`;
  return (
    <div className="grid gap-2">
      <TakeoverButton sessionId={session.id} className={`${CTA} h-13 w-full`} label={t('session.resumeInApp')} />
      <details className={`${DETAILS} [&>div]:mb-2`}>
        <summary className={SUMMARY}>{t('session.resumeInTerminal')}</summary>
        <div>{t('session.step1')}</div>
        <div>{t('session.step2')}</div>
        <CodeBlock text={command} language="bash" />
        <div>{t('session.step3')}</div>
        <CodeBlock text={resume} language="bash" />
      </details>
    </div>
  );
}
