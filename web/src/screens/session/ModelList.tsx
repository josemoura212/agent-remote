import { useState } from 'react';
import { Icon } from '../../components/Icon';
import { MODELS_PANEL } from '../../components/ui';
import { t } from '../../i18n';
import { readFavorites, saveFavorites } from '../../lib/storage';

const ROW = 'flex items-center pr-1.5 pl-4';

export interface ModelOption {
  value: string;
  label: string;
}

interface ModelListProps {
  available: ModelOption[];
  term: string;
  picked: string;
  onPick: (model: ModelOption) => void;
}

export function ModelList({ available, term, picked, onPick }: ModelListProps) {
  const [favorites, setFavorites] = useState(readFavorites);
  const wanted = term.trim().toLowerCase();
  const shown = available
    .filter(model => model.label.toLowerCase().includes(wanted))
    .sort((left, right) => Number(favorites.includes(right.value)) - Number(favorites.includes(left.value)));

  function toggle(value: string) {
    const next = favorites.includes(value) ? favorites.filter(other => other !== value) : [...favorites, value];
    setFavorites(next);
    saveFavorites(next);
  }

  if (!shown.length) {
    return (
      <div className={MODELS_PANEL}>
        <div className={ROW}><span className="m-0 text-13 text-dim">{t('model.none')}</span></div>
      </div>
    );
  }
  return (
    <div className={MODELS_PANEL}>
      {shown.map(function row(model) {
        return (
          <div key={model.value} className={ROW}>
            <button className="flex min-h-12.5 flex-1 items-center justify-between text-left" type="button" role="radio" aria-checked={picked === model.value} onClick={() => onPick(model)}>
              <span>{model.label}</span>
              <span className="font-semibold text-accent">{picked === model.value ? '✓' : ''}</span>
            </button>
            <button className="grid size-11 place-items-center text-muted aria-pressed:text-fg" type="button" aria-label={t('model.favorite')} aria-pressed={favorites.includes(model.value)} onClick={() => toggle(model.value)}>
              <Icon name="star" size={18} width={1.8} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
