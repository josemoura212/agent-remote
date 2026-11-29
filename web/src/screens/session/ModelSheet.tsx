import { useEffect, useRef, useState } from 'react';
import { api } from '../../api/client';
import { readUltracode, type MetaLoader } from '../../api/meta';
import type { Command } from '../../api/types';
import { PressGroup } from '../../components/PressGroup';
import { Sheet, type SheetHandle } from '../../components/Sheet';
import { INPUT, SECTION_TITLE } from '../../components/ui';
import { t } from '../../i18n';
import { efforts } from '../../i18n/labels';
import { warnError } from '../../lib/notices';
import { ModelList, type ModelOption } from './ModelList';
import { SessionActions } from './SessionActions';
import { settingsPatch, type Choice } from './choice';

const SEARCH = `${INPUT} h-12 w-full rounded-24 border-line3 bg-raised px-3.5 leading-[normal]`;
const BODY = 'grid min-h-0 flex-1 grid-cols-1 content-start gap-4.5 overflow-y-auto px-3 pt-1 pb-3';
const OPTION_LABEL = 'px-0 py-1';
const MODELS: ModelOption[] = [{ value: 'opus', label: 'Opus' }, { value: 'sonnet', label: 'Sonnet' }, { value: 'haiku', label: 'Haiku' }];

interface ModelSheetProps {
  path: string;
  meta: MetaLoader;
  choice: Choice;
  onChange: (patch: Partial<Choice>) => void;
  onInsert: (text: string) => void;
  onClose: () => void;
}

interface Loaded {
  available: ModelOption[];
  agents: Command[];
}

function modes(): [string, string][] {
  return [['default', t('model.askAlways')], ['plan', t('model.planOnly')]];
}

function switches(): [string, string][] {
  return [['off', t('model.off')], ['on', t('model.on')]];
}

function pressedSwitch(ultracode: boolean | null) {
  if (ultracode === null) return '';
  return ultracode ? 'on' : 'off';
}

export function ModelSheet({ path, meta, choice, onChange, onInsert, onClose }: ModelSheetProps) {
  const sheet = useRef<SheetHandle>(null);
  const [draft, setDraft] = useState(choice);
  const [term, setTerm] = useState('');
  const [loaded, setLoaded] = useState<Loaded | null>(null);

  function edit(patch: Partial<Choice>) {
    setDraft(current => ({ ...current, ...patch }));
  }

  function close() {
    sheet.current?.close();
  }

  async function apply() {
    const patch = settingsPatch(draft, choice);
    if (Object.keys(patch).length) await api(`${path}/settings`, 'POST', patch);
    onChange(draft);
    close();
  }

  useEffect(function loadOptions() {
    async function fill() {
      const [data, ultracode] = await Promise.all([meta.load(true), readUltracode(path)]);
      onChange({ ultracode });
      edit({ ultracode });
      const available = data.models.length ? data.models.map(entry => ({ value: entry.value, label: entry.displayName ?? entry.value })) : MODELS;
      setLoaded({ available, agents: data.agents });
    }
    fill().catch(warnError);
  }, []);

  const search = (
    <div className="flex-none px-3.5 pt-2 pb-[calc(var(--safe-bottom)+16px)]">
      <input className={SEARCH} type="search" placeholder={t('model.search')} aria-label={t('model.search')} autoComplete="off" value={term} onChange={event => setTerm(event.target.value)} />
    </div>
  );

  return (
    <Sheet ref={sheet} title={t('model.title')} foot={search} onApply={apply} onClose={onClose}>
      <div className={BODY}>
        {loaded ? (
          <>
            <section>
              <h3 className={SECTION_TITLE}>Claude</h3>
              <ModelList available={loaded.available} term={term} picked={draft.model} onPick={model => edit({ model: model.value, modelLabel: model.label })} />
            </section>
            <section>
              <h3 className={SECTION_TITLE}>{t('model.options')}</h3>
              <div className="grid gap-1.5 rounded-20 bg-surface px-4 py-2.5">
                <div className={OPTION_LABEL}>{t('new.reasoning')}</div>
                <PressGroup options={efforts()} initial={draft.effort} onChange={effort => edit({ effort })} onCard label={t('new.reasoning')} />
                <div className={OPTION_LABEL}>{t('model.permissions')}</div>
                <PressGroup options={modes()} initial={draft.mode} onChange={mode => edit({ mode })} two onCard label={t('model.permissions')} />
                <div className={OPTION_LABEL}>Ultracode</div>
                <PressGroup options={switches()} initial={pressedSwitch(draft.ultracode)} onChange={value => edit({ ultracode: value === 'on' })} two onCard label="Ultracode" />
              </div>
            </section>
            <SessionActions path={path} meta={meta} agents={loaded.agents} onInsert={onInsert} onClose={close} />
          </>
        ) : null}
      </div>
    </Sheet>
  );
}
