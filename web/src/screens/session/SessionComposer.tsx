import { memo, useEffect, useRef, useState } from 'react';
import { api, sessionPath } from '../../api/client';
import { makeMeta, readUltracode } from '../../api/meta';
import type { Command, Session } from '../../api/types';
import { Icon } from '../../components/Icon';
import { t } from '../../i18n';
import { Composer, type ComposerHandle } from '../composer/Composer';
import { ModelSheet } from './ModelSheet';
import { choiceLabel, INITIAL_CHOICE, type Choice } from './choice';

function terminalCommands(): Command[] {
  const names = ['clear', 'compact', 'model', 'context', 'cost', 'resume', 'reload-plugins', 'help'] as const;
  return names.map(name => ({ name, description: t(`command.${name}`) }));
}

// memo: the conversation redraws on every stream read, and the footer does not depend on it.
export const SessionComposer = memo(function SessionComposer({ session, status }: { session: Session; status: string }) {
  const path = sessionPath(session.id);
  const isApp = session.source === 'app';
  const isBridge = session.bridge === true;
  const usesSessionApi = isApp || isBridge;
  const [meta] = useState(() => makeMeta(path));
  const [choice, setChoice] = useState<Choice>(INITIAL_CHOICE);
  const [sheetOpen, setSheetOpen] = useState(false);
  const composer = useRef<ComposerHandle>(null);

  function change(patch: Partial<Choice>) {
    setChoice(current => ({ ...current, ...patch }));
  }

  useEffect(function loadMeta() {
    if (!isApp) return;
    readUltracode(path).then(ultracode => change({ ultracode }));
    meta.load(true);
  }, []);

  function getCommands(refresh: () => void) {
    // The bridge delivers the text as a request, not as a terminal command.
    if (isBridge) return [];
    const commands = isApp ? meta.get().commands : terminalCommands();
    // Redraw only if commands arrived: redrawing with an empty list becomes a loop that freezes the screen.
    if (isApp && !commands.length) meta.load().then(loaded => loaded.commands.length && refresh());
    return commands;
  }

  function stopWork() {
    if (usesSessionApi) return api(`${path}/interrupt`, 'POST', {});
    return api(`/api/panes/${session.pane}/key`, 'POST', { key: 'Escape' });
  }

  const chip = isApp ? (
    <button className="flex h-11 min-w-0 items-center gap-1.5 px-1.5 py-0 text-14 font-medium text-muted" type="button" onClick={() => setSheetOpen(true)}>
      <span className="truncate">{choiceLabel(choice)}</span>
      <Icon name="down" size={14} width={2} />
    </button>
  ) : null;

  return (
    <>
      <Composer ref={composer} sendPath={usesSessionApi ? `${path}/messages` : `/api/panes/${session.pane}/input`} sessionId={session.id}
        getCommands={getCommands} onStop={stopWork} busy={['busy', 'shell'].includes(status)} chip={chip} hideAttach={isBridge} />
      {sheetOpen ? (
        <ModelSheet path={path} meta={meta} choice={choice} onChange={change} onInsert={text => composer.current?.insert(text)} onClose={() => setSheetOpen(false)} />
      ) : null}
    </>
  );});
