import { useEffect, useRef, type KeyboardEvent } from 'react';
import { api } from '../api/client';
import { pollFailed } from '../api/link';
import { currentView, isCurrent } from '../app/navigation';
import { startPolling } from '../app/polling';
import { visibleScreen } from '../approvals/visible';
import { replaceRoute } from '../app/route';
import { Screen } from '../components/Screen';
import { INPUT, TEXT_DANGER } from '../components/ui';
import { t } from '../i18n';
import { act } from '../lib/act';
import { nearBottom, scrollToEnd } from '../lib/scroll';

const PANE_KEYS: [string, string][] = [['Escape', 'Esc'], ['Tab', 'Tab'], ['BTab', '⇧Tab'], ['C-c', '^C'], ['Up', '↑'], ['Down', '↓'], ['Left', '←'], ['Right', '→'], ['Enter', 'Enter'], ['BSpace', '⌫'], ['C-d', '^D'], ['1', '1'], ['2', '2'], ['3', '3'], ['y', 'y'], ['n', 'n']];

const KEYS = 'mb-2 flex gap-1.5 overflow-x-auto border-t border-line px-0 pt-2.5 pb-0 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden';
const KEY = 'h-11 min-w-12 flex-none rounded-10 border border-line2 bg-surface px-3 font-mono text-13 leading-[normal] font-medium';
const COMMAND = `${INPUT} h-12 min-w-0 flex-1 rounded-14 border-line2 bg-surface px-3.5 font-mono leading-[normal]`;
const OUTPUT = 'm-0 px-4 py-3.5 font-mono text-12h leading-5 font-normal wrap-anywhere whitespace-pre-wrap text-screen';

export function TerminalScreen({ pane, view }: { pane: number; view: number }) {
  const path = `/api/panes/${pane}`;
  const output = useRef<HTMLPreElement>(null);
  const command = useRef<HTMLInputElement>(null);
  const run = useRef<HTMLButtonElement>(null);

  useEffect(function pollScreen() {
    return startPolling({
      view,
      delay: 1000,
      async work(isAlive) {
        try {
          const { text: raw } = await api<{ text: string }>(`${path}/screen`);
          if (!isAlive()) return;
          // Requests of terminal sessions are approved from this screen: bidi would reorder the command shown.
          const text = visibleScreen(raw);
          const node = output.current!;
          if (node.textContent !== text) {
            const atBottom = nearBottom(200);
            node.textContent = text;
            if (atBottom) scrollToEnd();
          }
        } catch (error) {
          pollFailed(error);
        }
      },
    });
  }, [view, path]);

  function close(button: HTMLButtonElement) {
    const mine = currentView();
    if (!confirm(t('terminal.closeConfirm'))) return;
    act(button, async function closePane() {
      await api(`${path}/close`, 'POST', {});
      if (isCurrent(mine)) replaceRoute('#/');
    });
  }

  async function submit() {
    const input = command.current!;
    if (!input.value) return;
    await api(`${path}/input`, 'POST', { text: input.value });
    input.value = '';
  }

  function submitOnEnter(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    act(run.current!, submit);
  }

  const footer = (
    <>
      <div className={KEYS}>
        {PANE_KEYS.map(function keyButton([key, label]) {
          return (
            <button key={key} className={KEY} type="button" onClick={event => act(event.currentTarget, () => api(`${path}/key`, 'POST', { key }))}>{label}</button>
          );
        })}
      </div>
      <div className="flex gap-2">
        <input ref={command} className={COMMAND} placeholder={t('terminal.command')} aria-label={t('terminal.command')} autoCapitalize="off" autoComplete="off" spellCheck={false} onKeyDown={submitOnEnter} />
        <button ref={run} className="h-12 rounded-14 bg-fg px-4.5 text-15 font-semibold text-canvas" type="button" onClick={() => act(run.current!, submit)}>{t('terminal.run')}</button>
      </div>
    </>
  );

  return (
    <Screen title={t('common.terminal')} back="#/" variant="chat-bar" terminal footer={footer}
      actions={<button className={TEXT_DANGER} type="button" onClick={event => close(event.currentTarget)}>{t('terminal.close')}</button>}>
      <pre ref={output} className={OUTPUT} />
    </Screen>
  );
}
