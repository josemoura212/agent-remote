import { createElement, Fragment, type ReactNode } from 'react';

const INLINE = /(`[^`\n]+`|\*\*[^*\n]+\*\*|\*[^*\s][^*\n]*\*|\[[^\]\n]+\]\(https?:\/\/[^)\s]+\))/;

function hostOf(address: string) {
  try {
    return new URL(address).host;
  } catch {
    return address;
  }
}

function anchor(label: string, address: string) {
  // <bdi>: a bidi control in the link text must not reorder the destination shown beside it.
  const link = createElement('a', { href: address, target: '_blank', rel: 'noopener noreferrer' }, createElement('bdi', null, label));
  if (label === address) return link;
  return createElement(Fragment, null, link, ` (${hostOf(address)})`);
}

// All text goes in as text children: the transcript is untrusted. Never dangerouslySetInnerHTML.
export function inline(text: string): ReactNode[] {
  return text.split(INLINE).filter(Boolean).map(function render(part) {
    if (/^`[^`]+`$/.test(part)) return createElement('code', null, part.slice(1, -1));
    if (/^\*\*[^*]+\*\*$/.test(part)) return createElement('strong', null, ...inline(part.slice(2, -2)));
    if (/^\*[^*]+\*$/.test(part)) return createElement('em', null, ...inline(part.slice(1, -1)));
    const link = /^\[([^\]]+)\]\((https?:\/\/[^)]+)\)$/.exec(part);
    if (link) return anchor(link[1], link[2]);
    return part;
  });
}
