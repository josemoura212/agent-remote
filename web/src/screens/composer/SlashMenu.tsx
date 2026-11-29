import type { Command } from '../../api/types';
import { t } from '../../i18n';

interface SlashMenuProps {
  items: Command[];
  onPick: (value: string) => void;
}

export function SlashMenu({ items, onPick }: SlashMenuProps) {
  return (
    <div className="mb-2 max-h-[40vh] overflow-auto rounded-18 border border-line2 bg-surface p-1" role="listbox" aria-label={t('composer.commands')} hidden={!items.length}>
      {items.map(function option(command) {
        const name = command.name.replace(/^\//, '');
        return (
          <button key={command.name} className="flex min-h-12 w-full flex-col items-start rounded-12 px-3 py-2 text-left" type="button" role="option" onClick={() => onPick(`/${name} `)}>
            <b className="font-mono text-14 leading-[normal] font-medium">{`/${name}`}</b>
            {command.description ? <small className="max-w-full truncate text-13 text-muted">{command.description}</small> : null}
          </button>
        );
      })}
    </div>
  );
}
