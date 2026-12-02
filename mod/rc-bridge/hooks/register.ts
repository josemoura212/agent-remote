import type { Register } from 'claude-code';

const POLL_MS = 1000;

interface Command {
  action: 'send' | 'interrupt';
  text?: string;
}

function parse(raw: string): Command | undefined {
  try {
    return (JSON.parse(raw) as Command | null) ?? undefined;
  } catch {
    return undefined;
  }
}

export const register: Register = on => {
  let isPolling = false;
  let turnId: string | undefined;

  // Subagent turns fire these too: tracking them would leave interrupt pointing at no turn at all.
  on('turn.start', ($, e, next) => {
    if (e.agentId === undefined) turnId = e.turnId;
    return next(e);
  });

  on('turn.complete', ($, e, next) => {
    if (e.agentId === undefined) turnId = undefined;
    return next(e);
  });

  on('session.start', async ($, e, next) => {
    const home = await $.process.run(['printenv', 'HOME']);
    const root = `${home.stdout.trim()}/.config/agent-remote/inbox`;

    async function poll() {
      if (isPolling) return;
      isPolling = true;
      try {
        // Read on every tick: /clear changes the session id without restarting the mod.
        const inbox = `${root}/${await $.session.id()}`;
        // The daemon only offers sending to a session with a recent heartbeat.
        await $.fs.write(`${inbox}/alive`, `${Date.now()}`);
        const files = (await $.fs.list(inbox)).filter(entry => entry.kind === 'file' && entry.name.endsWith('.json'));
        for (const file of files.sort((a, b) => a.name.localeCompare(b.name))) {
          const path = `${inbox}/${file.name}`;
          // An oversized or unreadable file becomes empty: throwing here would stall the queue.
          const raw = await $.fs.read(path).catch(() => '');
          // Delete before parsing: an invalid file would stall the queue forever. If the daemon
          // already removed it on timeout, the app has reported that nothing was sent.
          const removed = await $.process.run(['rm', '--', path]);
          if (removed.exitCode !== 0) continue;
          const command = parse(raw);
          if (!command) continue;
          if (command.action === 'send' && command.text) void $.prompt.submit({ text: command.text, asUser: true });
          else if (command.action === 'interrupt' && turnId) await $.turn.abort({ turnId });
        }
      } finally {
        isPolling = false;
      }
    }

    $.clock.every(POLL_MS, () => void poll());
    return next(e);
  });
};
