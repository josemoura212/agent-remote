import type { ReactNode } from 'react';
import { FIELD, LABEL } from './ui';

interface FieldProps {
  id: string;
  label: string;
  children: ReactNode;
}

export function Field({ id, label, children }: FieldProps) {
  return (
    <div className={FIELD}>
      <label className={LABEL} htmlFor={id}>{label}</label>
      {children}
    </div>
  );
}
