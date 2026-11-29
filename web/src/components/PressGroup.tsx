import { useState } from 'react';

const OPTION = 'h-11 rounded-11 text-13 font-medium text-soft aria-pressed:bg-fg aria-pressed:text-canvas';

interface PressGroupProps {
  options: [string, string][];
  initial: string;
  onChange: (value: string) => void;
  label: string;
  allowEmpty?: boolean;
  two?: boolean;
  onCard?: boolean;
}

export function PressGroup({ options, initial, onChange, label, allowEmpty = false, two = false, onCard = false }: PressGroupProps) {
  const [value, setValue] = useState(initial);

  function press(key: string) {
    const next = value === key && allowEmpty ? '' : key;
    setValue(next);
    onChange(next);
  }

  return (
    <div className={`grid gap-1 rounded-14 p-1 ${two ? 'grid-cols-2' : 'grid-cols-5'} ${onCard ? 'bg-canvas' : 'bg-surface'}`} role="group" aria-label={label}>
      {options.map(([key, text]) => <button key={key} className={OPTION} type="button" aria-pressed={key === value} onClick={() => press(key)}>{text}</button>)}
    </div>
  );
}
