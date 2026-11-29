import { createElement, Fragment, type ReactNode } from 'react';
import { CodeBlock } from '../components/CodeBlock';
import { blocks } from './blocks';

export function rich(text: string, markdown: boolean): ReactNode {
  const parts = text.split(/^[ \t]*```([^\n]*)\n([\s\S]*?)\n?^[ \t]*```[ \t]*$\n?/m);
  const out: ReactNode[] = [];
  for (let index = 0; index < parts.length; index += 3) {
    const prose = parts[index];
    if (prose) out.push(...(markdown ? blocks(prose) : [prose]));
    if (index + 2 < parts.length) out.push(createElement(CodeBlock, { text: parts[index + 2], language: parts[index + 1].trim() }));
  }
  return createElement(Fragment, null, ...out);
}
