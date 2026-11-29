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

interface ToggleProps {
  label: string;
  hint: string;
  on: boolean;
  onChange: (on: boolean) => void;
}

export function Toggle({ label, hint, on, onChange }: ToggleProps) {
  return (
    <button className="flex min-h-13.5 w-full items-center gap-3 px-4 py-2 text-left" type="button" role="switch" aria-checked={on} onClick={() => onChange(!on)}>
      <span className="grid min-w-0 flex-1 gap-0.5">
        <span className="text-16">{label}</span>
        <span className="text-13 text-muted">{hint}</span>
      </span>
      <span className={`relative h-7.75 w-12.75 shrink-0 rounded-full transition-colors duration-200 motion-reduce:transition-none ${on ? 'bg-good' : 'bg-line3'}`}>
        <span className={`absolute top-0.5 left-0.5 size-6.75 rounded-full bg-fg shadow-sm transition-transform duration-200 motion-reduce:transition-none ${on ? 'translate-x-5' : ''}`} />
      </span>
    </button>
  );
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-5 grid gap-2">
      <h2 className="mx-2 my-0 text-14 font-medium text-muted">{title}</h2>
      <div className={PANEL}>{children}</div>
    </section>
  );
}
