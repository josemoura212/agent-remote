import { createElement, type ReactNode } from 'react';
import { LIST_ITEM, TABLE_RULE, list, table } from './elements';
import { inline } from './inline';

// In a single regex, trailing "#" cost the cube of the spaces and freeze the screen.
function headingOf(line: string) {
  const match = /^(#{1,6})\s+([^]*)$/.exec(line);
  if (!match) return null;
  const rest = match[2].trimEnd();
  let end = rest.length;
  while (rest[end - 1] === '#') end -= 1;
  const title = rest.slice(0, end).trimEnd();
  return title ? { level: match[1].length, title } : null;
}

export function blocks(source: string): ReactNode[] {
  const lines = source.split('\n');
  const out: ReactNode[] = [];
  let paragraph: string[] = [];
  function flush() {
    if (paragraph.length) out.push(createElement('p', null, ...inline(paragraph.join('\n'))));
    paragraph = [];
  }
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    const heading = headingOf(line);
    if (!line.trim()) {
      flush();
    } else if (heading) {
      flush();
      out.push(createElement(`h${Math.min(heading.level + 2, 6)}`, null, ...inline(heading.title)));
    } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flush();
      out.push(createElement('hr'));
    } else if (line.includes('|') && TABLE_RULE.test(lines[index + 1] ?? '')) {
      flush();
      let end = index + 2;
      while (end < lines.length && lines[end].trim() && lines[end].includes('|')) end += 1;
      out.push(table(lines.slice(index, end)));
      index = end - 1;
    } else if (LIST_ITEM.test(line)) {
      flush();
      let end = index + 1;
      while (end < lines.length && lines[end].trim() && (LIST_ITEM.test(lines[end]) || /^\s+\S/.test(lines[end]))) end += 1;
      out.push(list(lines.slice(index, end)));
      index = end - 1;
    } else if (/^>\s?/.test(line)) {
      flush();
      let end = index;
      while (end < lines.length && /^>\s?/.test(lines[end])) end += 1;
      out.push(createElement('blockquote', null, ...blocks(lines.slice(index, end).map(entry => entry.replace(/^>\s?/, '')).join('\n'))));
      index = end - 1;
    } else {
      paragraph.push(line);
    }
  }
  flush();
  return out;
}
