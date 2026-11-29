import { Icon } from '../../components/Icon';
import { t } from '../../i18n';
import type { ToolsItem } from './transcriptModel';

const SUMMARY = 'flex min-h-11 cursor-pointer list-none items-center gap-2.5 text-14 text-muted [&::-webkit-details-marker]:hidden';

const BODY = 'grid grid-cols-1 gap-2.5 rounded-12 bg-code px-3.5 py-3 font-mono text-12 leading-[19px] font-normal text-soft';

const PRE = 'm-0 wrap-anywhere whitespace-pre-wrap';

// The DOM owns <details> "open": the replay swap restores it through the "tools", "call" and data-tool markers.
export function ToolGroup({ group }: { group: ToolsItem }) {
  const { calls } = group;
  const failed = calls.some(call => call.failed);
  const last = calls.at(-1)!.title;
  return (
    <details className="tools group grid grid-cols-1 gap-2">
      <summary className={SUMMARY}>
        <span className={`grid ${failed ? 'text-bad' : 'text-good'}`}><Icon name={failed ? 'close' : 'check'} size={16} width={2.4} /></span>
        <span className="min-w-0 flex-1 truncate">{calls.length > 1 ? t('chat.tools', { count: calls.length, title: last }) : last}</span>
        <span className="grid transition-transform duration-150 ease-out group-open:rotate-180"><Icon name="down" size={16} width={2} /></span>
      </summary>
      <div className={BODY}>
        {calls.map(function callView(call, index) {
          return (
            <div key={index} className={call.failed ? 'call [&>pre:last-child]:text-bad' : 'call'} data-tool={call.id}>
              <div className="font-medium wrap-anywhere text-fg">{call.title}</div>
              <pre className={PRE}>{call.input}</pre>
              {call.results.map((result, position) => <pre key={position} className={PRE}>{result}</pre>)}
            </div>
          );
        })}
      </div>
    </details>
  );
}
