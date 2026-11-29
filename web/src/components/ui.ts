// Classes shared between screens. Height, width and background stay with the caller, so two utilities never compete.
export const CTA = 'grid place-items-center rounded-16 bg-fg text-16 font-semibold text-canvas';

export const INPUT = 'border text-16 font-normal outline-none focus:border-accent';

export const INPUT_PLAIN = `${INPUT} w-full rounded-14 border-line2 bg-surface px-3.5 leading-[normal]`;

export const TEXT_BUTTON = 'min-h-11 px-3 py-0 text-15 font-medium';

export const TEXT_DANGER = `${TEXT_BUTTON} text-bad`;

export const FIELD = 'grid gap-2';

export const LABEL = 'text-14 text-muted';

export const SECTION_TITLE = 'mx-2 mt-0 mb-1.5 text-14 font-medium text-muted';

export const ASK_TEXT = 'm-0 text-15 leading-[22px] text-ask-text';

export const DETAILS = 'text-14 text-muted';

export const SUMMARY = 'min-h-11 cursor-pointer px-0 py-2.5';

export const MODELS_PANEL = 'rounded-20 bg-surface py-0.5';

export const LIST_BUTTON = 'flex min-h-13 w-full flex-col items-start px-4 py-2 text-left';

export const LIST_BUTTON_HINT = 'max-w-full truncate text-13 text-muted';

export const PANEL = 'rounded-22 bg-surface py-0.5';
