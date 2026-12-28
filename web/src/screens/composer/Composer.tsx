import { useImperativeHandle, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from 'react';
import { api, uploadImage } from '../../api/client';
import { Icon } from '../../components/Icon';
import { t } from '../../i18n';
import { act } from '../../lib/act';
import { draftKeyOf } from '../../lib/storage';
import { addOutgoing, dropOutgoing, markSent } from '../session/outbox';
import { SlashMenu } from './SlashMenu';
import { Thumbs } from './Thumbs';
import { useAttachments } from './useAttachments';
import { clearSent, useDraft, type GetCommands } from './useDraft';
import { useVoice } from './useVoice';
import { VoiceStatus } from './VoiceStatus';

const TOOL = 'grid size-11 place-items-center rounded-12 font-mono text-18 leading-[normal] font-medium text-muted';

const ROUND = 'grid size-11 flex-none place-items-center rounded-full';

const SEND = `${ROUND} bg-fg text-canvas aria-busy:animate-pulse aria-busy:opacity-100 aria-busy:motion-reduce:animate-none aria-busy:motion-reduce:opacity-50`;

const TEXTAREA = 'max-h-40 min-h-12 resize-none border-0 bg-transparent px-2.5 py-3 leading-[23px] outline-none placeholder:text-dim';

export interface ComposerHandle {
  insert: (text: string) => void;
}

interface ComposerProps {
  sendPath: string;
  sessionId: string;
  getCommands: GetCommands;
  onStop: () => Promise<unknown>;
  busy: boolean;
  chip?: ReactNode;
  hideAttach: boolean;
  ref: Ref<ComposerHandle>;
}

export function Composer({ sendPath, sessionId, getCommands, onStop, busy, chip, hideAttach, ref }: ComposerProps) {
  const draftKey = draftKeyOf(sessionId);
  const { textarea, initial, value, menu, changed, insert } = useDraft(draftKey, getCommands);
  const { images, current, add, remove } = useAttachments();
  const voice = useVoice(appendSpoken);
  const [sending, setSending] = useState<boolean>();
  const picker = useRef<HTMLInputElement>(null);
  const attach = useRef<HTMLButtonElement>(null);
  const send = useRef<HTMLButtonElement>(null);

  useImperativeHandle(ref, () => ({ insert }));

  function appendSpoken(text: string) {
    const draft = textarea.current?.value.trimEnd();
    insert(draft ? `${draft} ${text}` : text);
  }

  async function submit() {
    const text = textarea.current!.value;
    const sent = current.current;
    if (!text.trim() && !sent.length) return;
    setSending(true);
    // A slash command never comes back as a message.
    const outgoing = text.trim() && !text.trimStart().startsWith('/') ? addOutgoing(sessionId, text) : undefined;
    try {
      const uploaded: string[] = [];
      for (const image of sent) uploaded.push(await uploadImage(image.blob));
      await api(sendPath, 'POST', uploaded.length ? { text, images: uploaded } : { text });
      if (outgoing) markSent(outgoing);
      remove(sent);
      clearSent(draftKey, text);
    } catch (error) {
      if (outgoing) dropOutgoing(outgoing);
      throw error;
    } finally {
      setSending(false);
    }
  }

  function trySubmit() {
    if (!send.current!.disabled) act(send.current!, submit);
  }

  function submitOnShortcut(event: KeyboardEvent) {
    if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') {
      event.preventDefault();
      trySubmit();
    }
  }

  return (
    <>
      <SlashMenu items={menu} onPick={insert} />
      <div className="flex flex-col rounded-24 border border-line2 bg-surface px-2 pt-1.5 pb-2 focus-within:border-focus-line">
        <Thumbs images={images} onRemove={image => remove([image])} />
        <VoiceStatus stream={voice.stream} working={voice.phase === 'working'} />
        <textarea ref={textarea} className={TEXTAREA} rows={1} aria-label={t('composer.message')} placeholder={t('composer.placeholder')} autoCapitalize="off" defaultValue={initial} onChange={changed} onKeyDown={submitOnShortcut} />
        <div className="flex items-center gap-1.5">
          <input ref={picker} type="file" accept="image/jpeg,image/png,image/webp,image/gif" multiple hidden onChange={() => act(attach.current!, () => add(picker.current!))} />
          <button ref={attach} className={TOOL} type="button" aria-label={t('composer.attach')} hidden={hideAttach} onClick={() => picker.current!.click()}>
            <Icon name="image" size={20} width={1.8} />
          </button>
          <button className={TOOL} type="button" aria-label={t('composer.commands')} onClick={() => insert('/')}>/</button>
          <button className={`${TOOL} aria-pressed:rounded-full aria-pressed:bg-bad aria-pressed:text-canvas aria-busy:animate-pulse motion-reduce:animate-none`} type="button" aria-label={t(voice.phase === 'recording' ? 'composer.voiceStop' : voice.phase === 'working' ? 'composer.voiceWorking' : 'composer.voice')} aria-pressed={voice.phase === 'recording'} aria-busy={voice.phase === 'working'} disabled={voice.phase === 'working'} onClick={voice.toggle}>
            {voice.phase === 'recording' ? <span className="size-3.5 rounded-3 bg-canvas" /> : <Icon name="mic" size={20} width={1.8} />}
          </button>
          {chip}
          <span className="flex-1" />
          <button className={`${ROUND} border border-closed`} type="button" aria-label={t('composer.stop')} hidden={!busy} onClick={event => act(event.currentTarget, onStop)}>
            <span className="size-3 rounded-3 bg-fg" />
          </button>
          <button ref={send} className={!value.trim() && !images.length ? `${SEND} opacity-35` : SEND} type="button" aria-label={sending ? t('composer.sending') : t('composer.send')} aria-busy={sending} onClick={trySubmit}>
            <Icon name="up" size={20} width={2.4} />
          </button>
        </div>
      </div>
    </>
  );
}
