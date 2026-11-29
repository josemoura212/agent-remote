const LARGE: Record<string, string> = {
  busy: 'border-accent bg-accent shadow-busy',
  shell: 'border-accent bg-accent shadow-busy',
  waiting: 'border-warn bg-warn shadow-waiting',
  closed: 'border-closed',
};

const SMALL: Record<string, string> = {
  busy: 'bg-accent',
  shell: 'bg-accent',
  waiting: 'bg-warn',
  idle: 'bg-dim',
  closed: 'bg-closed',
  online: 'bg-good',
};

export function Dot({ status, small = false }: { status: string; small?: boolean }) {
  if (small) return <span className={`inline-block size-1.75 flex-none rounded-full ${SMALL[status] ?? ''}`} />;
  return <span className={`inline-block size-2.5 flex-none rounded-full border-2 ${LARGE[status] ?? 'border-dim'}`} />;
}
