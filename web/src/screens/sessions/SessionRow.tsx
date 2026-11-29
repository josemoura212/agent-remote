import type { Session } from '../../api/types';
import { visible } from '../../approvals/visible';
import { Dot } from '../../components/Dot';
import { Icon } from '../../components/Icon';
import { statusLabel } from '../../i18n/labels';
import { ago, folderName } from '../../lib/format';

const ROW = 'grid min-h-11 grid-cols-[12px_minmax(0,1fr)_auto] items-center gap-x-3 px-0 py-4 text-fg';

const SUB = 'col-[2/4] truncate pt-0.75 text-muted';

export function SessionRow({ session }: { session: Session }) {
  const isShell = session.source === 'shell';
  const target = isShell ? `#/p/${session.pane}` : `#/s/${encodeURIComponent(session.id)}`;
  const project = visible(folderName(session.cwd));
  const kind = isShell ? 'shell' : session.kind;
  const subtitle = [project, statusLabel(session.status), ago(session.updatedAt)].filter(Boolean).join(' · ');
  return (
    <li className="border-b border-line">
      <a className={ROW} href={target}>
        {isShell ? <span className="grid place-items-center text-muted"><Icon name="prompt" size={12} width={3} /></span> : <Dot status={session.status} />}
        <span className="truncate text-17 font-medium">{visible(session.name ?? '?')}</span>
        <span className={`text-13 ${kind === 'claude' || isShell ? 'text-muted' : 'text-purple'}`}>{kind ?? ''}</span>
        <span className={`${SUB} ${isShell ? 'font-mono text-13 leading-[normal] font-normal' : 'text-14'}`}>{isShell ? visible(session.cwd) : subtitle}</span>
      </a>
    </li>
  );
}
