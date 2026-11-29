import { t } from '../i18n';
import { Icon, type IconName } from './Icon';

export type TabKey = 'sessions' | 'usage' | 'settings';

const TABS: [TabKey, string, 'nav.sessions' | 'nav.usage' | 'nav.settings', IconName][] = [['sessions', '#/', 'nav.sessions', 'chat'], ['usage', '#/usage', 'nav.usage', 'bars'], ['settings', '#/settings', 'nav.settings', 'sliders']];

const NAV = 'fixed bottom-[calc(var(--safe-bottom)+16px)] left-1/2 z-20 grid h-16 w-[min(340px,calc(100%-80px))] -translate-x-1/2 grid-cols-3 rounded-32 border border-line3 bg-glass p-1.25 backdrop-blur-tabs';

const TAB = 'flex flex-col items-center justify-center gap-0.5 rounded-27 text-11 font-medium text-muted aria-[current=page]:bg-canvas aria-[current=page]:text-fg';

export function Tabs({ active }: { active?: TabKey }) {
  return (
    <nav id="tabs" className={NAV} aria-label={t('nav.main')} hidden={!active}>
      {active ? TABS.map(function tab([key, href, label, icon]) {
        return (
          <a key={key} className={TAB} href={href} aria-current={key === active ? 'page' : undefined}>
            <Icon name={icon} size={21} width={2} />
            {t(label)}
          </a>
        );
      }) : null}
    </nav>
  );
}
