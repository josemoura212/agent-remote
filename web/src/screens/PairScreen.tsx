import { useRef, type FormEvent } from 'react';
import { pair } from '../app/route';
import { Field } from '../components/Field';
import { Screen } from '../components/Screen';
import { CTA, INPUT_PLAIN } from '../components/ui';
import { t } from '../i18n';
import { act } from '../lib/act';
import { PRODUCT } from '../lib/constants';

export function PairScreen() {
  const input = useRef<HTMLInputElement>(null);
  const button = useRef<HTMLButtonElement>(null);

  function submit(event: FormEvent) {
    event.preventDefault();
    act(button.current!, () => pair(input.current!.value.trim().split('#pair=').pop()!));
  }

  return (
    <Screen title={t('pair.title')} variant="compact">
      <form className="grid gap-4 px-2 py-6" onSubmit={submit}>
        <h2 className="m-0 text-22">{PRODUCT}</h2>
        <p className="m-0 text-muted">{t('pair.instructions')}</p>
        <Field id="code" label={t('pair.code')}>
          <input ref={input} className={`${INPUT_PLAIN} h-12.5`} id="code" autoComplete="off" autoCapitalize="off" spellCheck={false} />
        </Field>
        <button ref={button} className={`${CTA} h-13.5 w-full`} type="submit">{t('pair.submit')}</button>
      </form>
    </Screen>
  );
}
