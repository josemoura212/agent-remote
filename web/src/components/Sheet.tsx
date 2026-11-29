import { useImperativeHandle, useLayoutEffect, useRef, type ReactNode, type Ref } from 'react';
import { createPortal } from 'react-dom';
import { t } from '../i18n';
import { act } from '../lib/act';
import { Icon } from './Icon';

const DIALOG = 'mx-auto mt-auto mb-0 h-[calc(100%-44px-var(--safe-top))] max-h-none w-full max-w-col rounded-t-30 rounded-b-none border-0 bg-canvas p-0 text-fg open:flex open:flex-col';

const ROUND = 'grid size-11 place-items-center rounded-full';

export interface SheetHandle {
  close: () => void;
}

interface SheetProps {
  title: string;
  children: ReactNode;
  foot: ReactNode;
  onApply: () => Promise<void>;
  onClose: () => void;
  ref: Ref<SheetHandle>;
}

export function Sheet({ title, children, foot, onApply, onClose, ref }: SheetProps) {
  const dialog = useRef<HTMLDialogElement>(null);

  function close() {
    dialog.current?.close();
  }

  useImperativeHandle(ref, () => ({ close }), []);
  useLayoutEffect(() => dialog.current!.showModal(), []);

  return createPortal(
    <dialog ref={dialog} className={DIALOG} aria-label={title} onClose={onClose} onClick={event => event.target === dialog.current && close()}>
      <div className="mx-auto mt-2 mb-0 h-1.25 w-10 flex-none rounded-3 bg-grab" />
      <div className="flex flex-none items-center justify-between px-3.5 pt-2 pb-2.5">
        <button className={`${ROUND} bg-raised`} type="button" aria-label={t('common.close')} onClick={close}>
          <Icon name="close" size={18} width={2.4} />
        </button>
        <h2 className="m-0 text-17 font-semibold">{title}</h2>
        <button className={`${ROUND} bg-fg text-canvas`} type="button" aria-label={t('common.apply')} onClick={event => act(event.currentTarget, onApply)}>
          <Icon name="check" size={20} width={2.6} />
        </button>
      </div>
      {children}
      {foot}
    </dialog>,
    document.body,
  );
}
