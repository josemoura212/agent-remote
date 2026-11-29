import { t } from '../../i18n';
import { efforts } from '../../i18n/labels';

export interface Choice {
  model: string;
  modelLabel: string;
  effort: string;
  mode: string;
  ultracode: boolean | null;
}

export const INITIAL_CHOICE: Choice = { model: '', modelLabel: '', effort: '', mode: 'default', ultracode: null };

export function choiceLabel(choice: Choice) {
  const effort = efforts().find(([value]) => value === choice.effort)?.[1];
  return [choice.modelLabel || t('model.chip'), effort?.toLowerCase(), choice.ultracode ? 'ultracode' : null].filter(Boolean).join(', ');
}

export function settingsPatch(draft: Choice, choice: Choice) {
  const patch: Partial<Choice> = {};
  if (draft.model && draft.model !== choice.model) patch.model = draft.model;
  if (draft.effort && draft.effort !== choice.effort) patch.effort = draft.effort;
  if (draft.mode !== choice.mode) patch.mode = draft.mode;
  if (draft.ultracode !== choice.ultracode) patch.ultracode = draft.ultracode;
  return patch;
}
