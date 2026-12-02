import { t } from '../i18n';

// Control and bidi characters would be invisible or reordered, and what gets approved would not be what is read.
// Non-ASCII spaces and the blank braille (U+2800) read as a space, but in the shell they are part of the name.
const HIDDEN_CHARS = /(?![\n\t ])[\p{Cc}\p{Cf}\p{Zs}\p{Zl}\p{Zp}\u{2800}\p{Default_Ignorable_Code_Point}]/gu;

// A letter from another alphabet passes for Latin (Cyrillic "а"), and a combining mark alters its neighbor.
const LOOKALIKE_CHARS = /\p{M}|(?!\p{Script=Latin})\p{L}/gu;

function escapeChar(char: string) {
  return `\\u{${char.codePointAt(0)!.toString(16)}}`;
}

// Format and control characters only (bidi, zero-width): the Claude TUI draws with no-break spaces and emoji
// selectors, and escaping those would bury the screen in \u{a0}.
const SCREEN_CHARS = /(?![\n\t])[\p{Cc}\p{Cf}]/gu;

export function visible(text: unknown) {
  return String(text).replace(HIDDEN_CHARS, escapeChar);
}

export function visibleScreen(text: string) {
  return text.replace(SCREEN_CHARS, escapeChar);
}

// Only for what the computer will run or open: in running text other alphabets are legitimate.
export function visibleTarget(text: unknown) {
  return visible(text).replace(LOOKALIKE_CHARS, escapeChar);
}

export function question(name: string) {
  return name === 'Bash' ? t('approval.runCommand') : t('approval.useTool', { name: visible(name) });
}
