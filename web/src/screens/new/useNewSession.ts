import { useRef, useState } from 'react';
import { api } from '../../api/client';
import { knownFolders } from '../../api/folders';
import type { Profile } from '../../api/types';
import { isCurrent } from '../../app/navigation';
import { replaceRoute } from '../../app/route';
import { t } from '../../i18n';
import { act } from '../../lib/act';
import { folderName } from '../../lib/format';

export function useNewSession(profiles: Profile[], view: number) {
  function profileFolders(id: string) {
    const own = profiles.find(profile => profile.id === id)?.folders;
    return own?.length ? own : knownFolders();
  }

  function isClaude(id: string) {
    return profiles.find(profile => profile.id === id)?.type === 'claude';
  }

  const [agent, setAgent] = useState(() => profiles[0]?.id ?? 'shell');
  const [folders, setFolders] = useState(() => profileFolders(agent));
  // Fixed: if defaultValue changed with the list, React would swap the folder of a field not edited yet.
  const [initialCwd] = useState(() => folders[0] ?? '');
  const cwd = useRef<HTMLInputElement>(null);
  const first = useRef<HTMLTextAreaElement>(null);
  const effort = useRef('medium');
  const agents: [string, string][] = [...profiles.map((profile): [string, string] => [profile.id, profile.label]), ['shell', t('common.terminal')]];

  function chooseAgent(id: string) {
    setAgent(id);
    if (id === 'shell') return;
    const options = profileFolders(id);
    setFolders(options);
    if (!options.includes(cwd.current!.value)) cwd.current!.value = options[0] ?? '';
  }

  async function create() {
    const dir = cwd.current!.value.trim();
    if (!dir) throw new Error(t('error.folder'));
    const name = folderName(dir);
    if (agent === 'shell') {
      const { pane } = await api<{ pane: number }>('/api/panes', 'POST', { cwd: dir, name });
      if (isCurrent(view)) replaceRoute(`#/p/${pane}`);
      return;
    }
    const body: Record<string, unknown> = { profile: agent, cwd: dir, name };
    if (isClaude(agent)) {
      Object.assign(body, { firstMessage: first.current!.value, plan: false });
      if (effort.current) body.effort = effort.current;
    }
    const created = await api<{ id: string; pane?: number }>('/api/sessions', 'POST', body);
    if (!isCurrent(view)) return;
    replaceRoute(created.pane === undefined ? `#/s/${encodeURIComponent(created.id)}` : `#/p/${created.pane}`);
  }

  return {
    agent,
    agents,
    folders,
    initialCwd,
    cwd,
    first,
    effort,
    claude: isClaude(agent),
    chooseAgent,
    open: (button: HTMLButtonElement) => act(button, create),
  };
}

export interface NewSessionForm extends ReturnType<typeof useNewSession> {}
