import { useState } from 'react';
import { t } from '../i18n';
import { act } from '../lib/act';
import { copy } from '../lib/clipboard';

export function CodeBlock({ text, language }: { text: string; language: string }) {
  const [copied, setCopied] = useState(false);

  async function copyText() {
    await copy(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  }

  return (
    <div className="overflow-hidden rounded-14 border border-line bg-code">
      <div className="flex items-center justify-between border-b border-line pr-1.5 pl-3.5 text-13 text-muted">
        <span>{language || t('common.code')}</span>
        <button className="h-11 px-2 text-13 font-medium text-fg" type="button" onClick={event => act(event.currentTarget, copyText)}>{copied ? t('common.copied') : t('common.copy')}</button>
      </div>
      <pre className="m-0 overflow-x-auto p-3.5 font-mono text-13 leading-[21px] font-medium">{text}</pre>
    </div>
  );
}
