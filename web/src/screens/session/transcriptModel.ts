import type { ReactNode } from 'react';
import type { PermissionRequest, StreamEvent } from '../../api/types';
import { t } from '../../i18n';
import { imagesMarker, serverText } from '../../i18n/server';
import { TAP_GUARD_MS } from '../../lib/constants';
import { rich } from '../../markdown/rich';

export interface ToolCall {
  id: string;
  name: string;
  title: string;
  input: string;
  results: string[];
  failed: boolean;
}

export interface ToolsItem {
  kind: 'tools';
  key: number;
  calls: ToolCall[];
}

export interface ApprovalItem {
  kind: 'approval';
  key: number;
  request: PermissionRequest;
  heldUntil: number;
}

export interface MessageItem {
  kind: 'message';
  key: number;
  role: string;
  body: ReactNode;
  at?: number;
}

export interface NoteItem {
  kind: 'note';
  key: number;
  text: string;
}

export type Item = ToolsItem | ApprovalItem | MessageItem | NoteItem;

// The queue always stays at the end, out of the way of command grouping: that is why it is not an item.
// These functions change the draft in place (copying the list per event costs the square of the replay).
// Items never change, they are replaced; React always gets a copy.
export interface Transcript {
  items: Item[];
  queue: string[];
}

let nextKey = 0;

function newKey() {
  nextKey += 1;
  return nextKey;
}

export function emptyTranscript(): Transcript {
  return { items: [], queue: [] };
}

export function copyTranscript({ items, queue }: Transcript): Transcript {
  return { items: [...items], queue };
}

export function hasContent(transcript: Transcript) {
  return transcript.items.length > 0 || transcript.queue.length > 0;
}

export function holdApprovals({ items }: Transcript) {
  const heldUntil = Date.now() + TAP_GUARD_MS;
  for (const [index, item] of items.entries()) {
    if (item.kind === 'approval') items[index] = { ...item, heldUntil };
  }
}

function addCall(items: Item[], event: StreamEvent) {
  const title = `${event.name}${event.summary ? ` · ${event.summary}` : ''}`;
  const call: ToolCall = { id: event.id, name: event.name, title, input: event.input, results: [], failed: false };
  const last = items.at(-1);
  if (last?.kind === 'tools') items[items.length - 1] = { ...last, calls: [...last.calls, call] };
  else items.push({ kind: 'tools', key: newKey(), calls: [call] });
}

// In a terminal session the question dialog only shows as a call that has no result yet.
export function openQuestion({ items }: Transcript): { id: string; input: string } | null {
  const last = items.at(-1);
  if (last?.kind !== 'tools') return null;
  const call = last.calls.at(-1);
  if (call?.name !== 'AskUserQuestion' || call.results.length) return null;
  return { id: call.id, input: call.input };
}

function addResult(items: Item[], event: StreamEvent) {
  for (const [index, item] of items.entries()) {
    if (item.kind !== 'tools') continue;
    const target = item.calls.find(call => call.id === event.id);
    if (!target) continue;
    const answered: ToolCall = { ...target, results: [...target.results, event.text || t('chat.noOutput')], failed: target.failed || Boolean(event.isError) };
    items[index] = { ...item, calls: item.calls.map(call => (call === target ? answered : call)) };
    return;
  }
}

// Conversation content is never translated: only the daemon's errors and its images marker.
function shownText({ type, text }: StreamEvent) {
  if (type === 'error') return serverText(text);
  if (type === 'user') return imagesMarker(text);
  return text;
}

function itemOf(event: StreamEvent): Item {
  if (event.type === 'permission_request') {
    const { requestId, name, args, input } = event;
    return { kind: 'approval', key: newKey(), request: { requestId, name, args, input }, heldUntil: Date.now() + TAP_GUARD_MS };
  }
  if (event.type === 'note') return { kind: 'note', key: newKey(), text: serverText(event.text) };
  const at = event.at === undefined ? undefined : new Date(event.at).getTime();
  return {
    kind: 'message',
    key: newKey(),
    role: event.type,
    body: rich(shownText(event), event.type !== 'user' && event.type !== 'error'),
    at: Number.isNaN(at) ? undefined : at,
  };
}

export function applyEvent(transcript: Transcript, event: StreamEvent) {
  const { items } = transcript;
  if (event.type === 'reset') {
    transcript.items = [];
    transcript.queue = [];
  } else if (event.type === 'permission_resolved') {
    const resolved = items.findIndex(item => item.kind === 'approval' && item.request.requestId === event.requestId);
    if (resolved >= 0) items.splice(resolved, 1);
    // A card leaving moves the others.
    holdApprovals(transcript);
  } else if (event.type === 'queue') {
    transcript.queue = event.items.length ? event.items : [];
  } else if (event.type === 'tool_use') {
    addCall(items, event);
  } else if (event.type === 'tool_result') {
    addResult(items, event);
  } else {
    items.push(itemOf(event));
  }
}
