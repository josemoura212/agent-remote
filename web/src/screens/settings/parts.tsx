import type { ReactNode } from 'react';
import { Icon } from '../../components/Icon';
import { PANEL } from '../../components/ui';

interface SettingProps {
  label: string;
  value?: string;
  onClick?: (button: HTMLButtonElement) => void;
  danger?: boolean;
}

export function Setting({ label, value, onClick, danger }: SettingProps) {
  const content = (
    <>
      <span className="min-w-0 flex-1">{label}</span>
      {value === undefined ? null : <span className="text-15 text-muted">{value}</span>}
      {onClick ? <span className="grid text-dim"><Icon name="right" size={16} width={2.4} /></span> : null}
    </>
  );
  const className = `flex min-h-13.5 w-full items-center gap-3 px-4 py-0 text-left text-16 ${danger ? 'text-bad' : ''}`;
  if (!onClick) return <div className={className}>{content}</div>;
  return <button className={className} type="button" onClick={event => onClick(event.currentTarget)}>{content}</button>;
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-5 grid gap-2">
      <h2 className="mx-2 my-0 text-14 font-medium text-muted">{title}</h2>
      <div className={PANEL}>{children}</div>
    </section>
  );
}
