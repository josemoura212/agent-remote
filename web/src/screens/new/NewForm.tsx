import { Field } from '../../components/Field';
import { PressGroup } from '../../components/PressGroup';
import { FIELD, INPUT, INPUT_PLAIN, LABEL } from '../../components/ui';
import { t } from '../../i18n';
import { efforts } from '../../i18n/labels';
import type { NewSessionForm } from './useNewSession';

const AGENT = 'h-15 rounded-14 border border-line2 px-3.5 text-left text-15 font-medium aria-pressed:border-fg aria-pressed:bg-raised aria-pressed:shadow-chosen';

const TEXTAREA = `${INPUT} w-full resize-none rounded-14 border-line2 bg-surface px-3.5 py-3 leading-[23px]`;

export function NewForm({ form }: { form: NewSessionForm }) {
  const { agent, agents, folders, initialCwd, cwd, first, effort, claude, chooseAgent } = form;
  return (
    <div className="grid gap-5.5 px-2 pt-2 pb-0">
      <div className={FIELD} role="group" aria-label={t('new.agent')}>
        <div className={LABEL}>{t('new.agent')}</div>
        <div className="grid grid-cols-2 gap-2">
          {agents.map(([id, label]) => <button key={id} className={AGENT} type="button" aria-pressed={id === agent} onClick={() => chooseAgent(id)}>{label}</button>)}
        </div>
      </div>
      <Field id="cwd" label={t('new.folder')}>
        <input ref={cwd} className={`${INPUT_PLAIN} h-12.5 font-mono`} id="cwd" list="folders" defaultValue={initialCwd} autoCapitalize="off" autoComplete="off" spellCheck={false} />
      </Field>
      <datalist id="folders">
        {folders.map(folder => <option key={folder} value={folder} />)}
      </datalist>
      <div className="grid gap-5.5" hidden={!claude}>
        <div className={FIELD}>
          <div className={LABEL}>{t('new.reasoning')}</div>
          <PressGroup options={efforts()} initial="medium" onChange={value => (effort.current = value)} allowEmpty label={t('new.reasoning')} />
        </div>
        <Field id="first" label={t('new.firstMessage')}>
          <textarea ref={first} className={TEXTAREA} id="first" rows={3} />
        </Field>
      </div>
    </div>
  );
}
