import { useLayoutEffect, useRef, type ReactNode, type RefObject } from 'react';
import { setLink } from '../api/link';
import { goBack } from '../app/route';
import { t } from '../i18n';
import { nearBottom, scrollToEnd } from '../lib/scroll';
import { IconButton } from './IconButton';
import { JumpButton } from './JumpButton';
import { Tabs, type TabKey } from './Tabs';
import { footerClass, headerClass, mainClass, subClass, TITLE, type Variant } from './layout';

interface ScreenProps {
  title: ReactNode;
  sub?: ReactNode;
  back?: string;
  actions?: ReactNode;
  variant?: Variant;
  tab?: TabKey;
  chat?: boolean;
  terminal?: boolean;
  status?: string;
  footer?: ReactNode;
  mainRef?: RefObject<HTMLElement | null>;
  children?: ReactNode;
}

export function Screen({ title, sub, back, actions, variant = 'top', tab, chat = false, terminal = false, status, footer, mainRef, children }: ScreenProps) {
  const ownMainRef = useRef<HTMLElement>(null);
  const main = mainRef ?? ownMainRef;
  const footerRef = useRef<HTMLElement>(null);

  useLayoutEffect(function resetScreen() {
    setLink('api', true);
    window.scrollTo(0, 0);
  }, []);

  useLayoutEffect(function markBody() {
    document.body.className = [terminal ? 'terminal bg-code' : '', tab ? 'has-tabs' : ''].filter(Boolean).join(' ');
  }, [terminal, tab]);

  // The footer changes height: without this it covers a request's options in the conversation.
  useLayoutEffect(function watchFooter() {
    const node = footerRef.current!;
    function measure() {
      const follow = main.current?.classList.contains('chat') && nearBottom();
      document.documentElement.style.setProperty('--footer-h', `${node.hidden ? 0 : node.offsetHeight}px`);
      if (follow) scrollToEnd();
    }
    if (node.hidden) document.documentElement.style.setProperty('--footer-h', '0px');
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [main]);

  return (
    <>
      <header id="header" className={headerClass(variant, terminal)}>
        {back ? <IconButton label={t('common.back')} icon="back" onClick={() => goBack(back)} /> : null}
        <div className="min-w-0 flex-1">
          <h1 className={`m-0 truncate font-semibold ${TITLE[variant]}`}>{title}</h1>
          {sub ? <div className={subClass(variant)}>{sub}</div> : null}
        </div>
        {actions}
      </header>
      <main id="main" ref={main} className={mainClass({ chat, terminal, tabs: Boolean(tab) })} data-status={status}>{children}</main>
      <footer id="footer" className={footerClass(terminal)} ref={footerRef} hidden={!footer}>{footer}</footer>
      <Tabs active={tab} />
      <JumpButton chat={chat} mainRef={main} />
    </>
  );
}
