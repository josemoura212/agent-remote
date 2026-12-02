import type { ReactNode } from 'react';
import type { PermissionRequest } from '../api/types';
import { ASK_TEXT, DETAILS, SUMMARY } from '../components/ui';
import { t } from '../i18n';
import { visible, visibleTarget } from './visible';

interface KnownView {
  keys: string[];
  nodes: ReactNode;
}

const openRequests = new Set<string>();

const TARGET_KEYS = ['command', 'file_path', 'notebook_path', 'url'];

// In formatted JSON each string sits on a single line: the field's whole line stands for its value.
const TARGET_LINE = /^\s*"(?:command|file_path|notebook_path|url)": /;

const CODE = 'm-0 rounded-12 bg-ask-code px-3.5 py-3 font-mono text-13 leading-5 font-medium wrap-anywhere whitespace-pre-wrap';

const COLORS = { plain: 'text-paper', removed: 'text-bad', added: 'text-good', extra: 'text-warn' };

// No max height: a dangerous part would be hidden above the allow button.
function CodeView({ text, kind = 'plain' }: { text: unknown; kind?: keyof typeof COLORS }) {
  return <pre className={`${CODE} ${COLORS[kind]}`}>{visible(text)}</pre>;
}

function Path({ value }: { value: unknown }) {
  return <p className="m-0 font-mono text-13 leading-5 font-medium wrap-anywhere whitespace-pre-wrap text-paper">{visible(value ?? '')}</p>;
}

function prefixed(text: string, sign: string) {
  return text === '' ? `${sign} ${t('approval.nothing')}` : text.split('\n').map(line => `${sign} ${line}`).join('\n');
}

function visibleJson(json: string) {
  return String(json).split('\n').map(line => (TARGET_LINE.test(line) ? visibleTarget(line) : visible(line))).join('\n');
}

function visibleEntry([key, value]: [string, unknown]) {
  const line = `${key}: ${typeof value === 'string' ? value : JSON.stringify(value)}`;
  return TARGET_KEYS.includes(key) ? visibleTarget(line) : visible(line);
}

function knownView(name: string, args: Record<string, unknown>): KnownView | null {
  if (name === 'Bash' && typeof args.command === 'string') {
    return {
      keys: ['command', 'description'],
      nodes: (
        <>
          <CodeView text={visibleTarget(args.command)} />
          {args.description ? <p className={`${ASK_TEXT} wrap-anywhere whitespace-pre-wrap`}>{t('approval.modelSays', { text: visible(args.description) })}</p> : null}
        </>
      ),
    };
  }
  if (name === 'Write' && typeof args.content === 'string') {
    return {
      keys: ['file_path', 'content'],
      nodes: (
        <>
          <Path value={visibleTarget(args.file_path ?? '')} />
          <CodeView text={args.content || t('approval.emptyFile')} />
        </>
      ),
    };
  }
  if (name === 'Edit' && typeof args.old_string === 'string' && typeof args.new_string === 'string') {
    return {
      keys: ['file_path', 'old_string', 'new_string'],
      nodes: (
        <>
          <Path value={visibleTarget(args.file_path ?? '')} />
          <CodeView text={prefixed(args.old_string, '-')} kind="removed" />
          <CodeView text={prefixed(args.new_string, '+')} kind="added" />
        </>
      ),
    };
  }
  if (name === 'NotebookEdit' && typeof args.new_source === 'string') {
    return {
      keys: ['notebook_path', 'new_source'],
      nodes: (
        <>
          <Path value={visibleTarget(args.notebook_path ?? '')} />
          <CodeView text={args.new_source || t('approval.empty')} />
        </>
      ),
    };
  }
  return null;
}

export function RequestView({ request }: { request: PermissionRequest }) {
  const { requestId, name, args, input } = request;
  const view = knownView(name, args ?? {});
  if (!view) return <CodeView text={visibleJson(input)} />;
  // Any other field also changes what runs: it is never left only in the collapsed JSON.
  const extras = Object.entries(args!).filter(([key]) => !view.keys.includes(key)).map(visibleEntry);

  function remember(open: boolean) {
    if (open) openRequests.add(requestId);
    else openRequests.delete(requestId);
  }

  return (
    <>
      {view.nodes}
      {extras.length ? <CodeView text={extras.join('\n')} kind="extra" /> : null}
      <details className={DETAILS} open={openRequests.has(requestId)} onToggle={event => remember(event.currentTarget.open)}>
        <summary className={SUMMARY}>{t('approval.fullJson')}</summary>
        <CodeView text={visibleJson(input)} />
      </details>
    </>
  );
}
