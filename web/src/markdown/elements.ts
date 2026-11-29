import { createElement } from 'react';
import { inline } from './inline';

export const LIST_ITEM = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/;
export const TABLE_RULE = /^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$/;

function cells(line: string) {
  return line.trim().replace(/^\||\|$/g, '').split('|').map(cell => cell.trim());
}

export function table(lines: string[]) {
  const head = cells(lines[0]);
  const rows = lines.slice(2).map(cells);
  return createElement('div', { className: 'table-wrap' }, createElement('table', null,
    createElement('thead', null, createElement('tr', null, ...head.map(cell => createElement('th', null, ...inline(cell))))),
    createElement('tbody', null, ...rows.map(row => createElement('tr', null, ...head.map((_, index) => createElement('td', null, ...inline(row[index] ?? ''))))))));
}

export function list(lines: string[]) {
  const items: { depth: number; text: string }[] = [];
  for (const line of lines) {
    const match = LIST_ITEM.exec(line);
    if (match) items.push({ depth: Math.min(Math.floor(match[1].length / 2), 3), text: match[3] });
    else items.at(-1)!.text += `\n${line.trim()}`;
  }
  const first = LIST_ITEM.exec(lines[0])!;
  const ordered = /^\d/.test(first[2]);
  const attributes = ordered ? { start: parseInt(first[2], 10) } : null;
  return createElement(ordered ? 'ol' : 'ul', attributes,
    ...items.map(item => createElement('li', { className: item.depth ? `d${item.depth}` : undefined }, ...inline(item.text))));
}
