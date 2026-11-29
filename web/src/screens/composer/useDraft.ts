import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Command } from '../../api/types';
import { readDraft, saveDraft } from '../../lib/storage';

export interface GetCommands {
  (refresh: () => void): Command[];
}

interface SentField {
  value: () => string;
  clear: () => void;
}

const mounted = new Map<string, SentField>();

// The screen may have been rebuilt during the send: the field that counts is the one in the footer now.
export function clearSent(draftKey: string, sent: string) {
  const field = mounted.get(draftKey);
  if (!field) {
    if (readDraft(draftKey) === sent) saveDraft(draftKey, '');
  } else if (field.value() === sent) {
    field.clear();
  }
}

export function useDraft(draftKey: string, getCommands: GetCommands) {
  const textarea = useRef<HTMLTextAreaElement>(null);
  const [initial] = useState(() => readDraft(draftKey));
  const [value, setValue] = useState(initial);
  const [menu, setMenu] = useState<Command[]>([]);

  function resize() {
    const node = textarea.current;
    if (!node) return;
    node.style.height = 'auto';
    node.style.height = `${Math.min(node.scrollHeight, 160)}px`;
  }

  function updateMenu() {
    const node = textarea.current;
    if (!node) return;
    const match = /^\/([\w:.-]*)$/.exec(node.value);
    if (!match) {
      setMenu([]);
      return;
    }
    const query = match[1].toLowerCase();
    setMenu(getCommands(updateMenu).filter(command => command.name.replace(/^\//, '').toLowerCase().startsWith(query)));
  }

  function changed() {
    const text = textarea.current!.value;
    saveDraft(draftKey, text);
    resize();
    updateMenu();
    setValue(text);
  }

  function replace(text: string) {
    if (!textarea.current) return;
    textarea.current.value = text;
    changed();
  }

  function insert(text: string) {
    replace(text);
    textarea.current?.focus();
  }

  useLayoutEffect(resize, []);
  useEffect(function register() {
    const field: SentField = { value: () => textarea.current?.value ?? '', clear: () => replace('') };
    mounted.set(draftKey, field);
    return function unregister() {
      if (mounted.get(draftKey) === field) mounted.delete(draftKey);
    };
  }, [draftKey]);

  return { textarea, initial, value, menu, changed, insert };
}
