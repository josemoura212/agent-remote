export type Variant = 'top' | 'compact' | 'chat-bar';

interface Kind {
  chat: boolean;
  terminal: boolean;
  tabs: boolean;
}

const HEADER: Record<Variant, string> = {
  top: 'justify-between px-5 pt-[calc(var(--safe-top)+20px)] pb-4',
  compact: 'sticky top-0 z-5 justify-between px-5 pt-[calc(var(--safe-top)+16px)] pb-2',
  'chat-bar': 'sticky top-0 z-5 border-b border-line px-3 pt-[calc(var(--safe-top)+8px)] pb-3',
};

export const TITLE: Record<Variant, string> = {
  top: 'text-28 leading-[34px] tracking-[-0.6px]',
  compact: 'text-22 leading-7 tracking-[-0.4px]',
  'chat-bar': 'text-18 leading-6 tracking-[0px]',
};

export function headerClass(variant: Variant, terminal: boolean) {
  const base = `mx-auto my-0 flex max-w-col items-center gap-2 ${HEADER[variant]}`;
  if (variant === 'top') return base;
  return `${base} ${terminal ? 'bg-code' : 'bg-canvas'}`;
}

export function subClass(variant: Variant) {
  const size = variant === 'chat-bar' ? 'min-h-4.5 text-13' : 'min-h-5 text-14';
  return `m-0 mt-0.5 flex items-center gap-2 text-muted ${size}`;
}

export function mainClass({ chat, terminal, tabs }: Kind) {
  const base = 'mx-auto my-0 max-w-col overflow-x-clip';
  if (terminal) return `${base} p-0 pb-[calc(var(--footer-h)+12px)]`;
  if (chat) return `chat ${base} flex flex-col gap-4.5 p-5 pb-[calc(var(--footer-h)+24px)] *:max-w-full *:min-w-0`;
  if (tabs) return `${base} px-3 pt-0 pb-30`;
  return `${base} px-3 pt-0 pb-[calc(var(--footer-h)+24px)]`;
}

export function footerClass(terminal: boolean) {
  const fade = terminal
    ? 'bg-[linear-gradient(to_bottom,transparent,var(--color-code)_18px)]'
    : 'bg-[linear-gradient(to_bottom,transparent,var(--color-canvas)_18px)]';
  return `fixed right-0 bottom-0 left-0 z-10 px-3 pt-2 pb-[calc(var(--safe-bottom)+16px)] *:mx-auto *:max-w-[calc(var(--container-col)-24px)] ${fade}`;
}
