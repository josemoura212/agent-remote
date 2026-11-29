import { useEffect, useState, type RefObject } from 'react';
import { t } from '../i18n';
import { Icon } from './Icon';

const JUMP = 'jump fixed right-[max(16px,calc(50%-var(--container-col)/2+16px))] bottom-[calc(var(--footer-h)+12px)] z-8 grid size-11 place-items-center rounded-full border border-line3 bg-raised shadow-jump';

interface JumpButtonProps {
  chat: boolean;
  mainRef: RefObject<HTMLElement | null>;
}

export function JumpButton({ chat, mainRef }: JumpButtonProps) {
  const [hidden, setHidden] = useState(true);

  useEffect(function followScroll() {
    function sync() {
      const below = document.body.scrollHeight - window.innerHeight - window.scrollY;
      setHidden(!chat || below < 240);
    }
    window.addEventListener('scroll', sync, { passive: true });
    window.addEventListener('resize', sync);
    const observer = new ResizeObserver(sync);
    observer.observe(mainRef.current!);
    sync();
    return function stopFollowing() {
      window.removeEventListener('scroll', sync);
      window.removeEventListener('resize', sync);
      observer.disconnect();
    };
  }, [chat, mainRef]);

  return (
    <button className={JUMP} type="button" aria-label={t('nav.jumpToBottom')} hidden={hidden} onClick={() => window.scrollTo({ top: document.body.scrollHeight, behavior: 'smooth' })}>
      <Icon name="down" size={22} width={2.4} />
    </button>
  );
}
