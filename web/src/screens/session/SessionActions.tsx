import { api } from '../../api/client';
import type { MetaLoader } from '../../api/meta';
import type { Command } from '../../api/types';
import { currentView, isCurrent } from '../../app/navigation';
import { replaceRoute } from '../../app/route';
import { LIST_BUTTON, LIST_BUTTON_HINT, MODELS_PANEL, SECTION_TITLE } from '../../components/ui';
import { t } from '../../i18n';
import { act } from '../../lib/act';
import { notify } from '../../lib/notices';

const RELOAD_COMMANDS = ['/reload-plugins', '/reload-skills'];

interface SessionActionsProps {
  path: string;
  meta: MetaLoader;
  agents: Command[];
  onInsert: (text: string) => void;
  onClose: () => void;
}

export function SessionActions({ path, meta, agents, onInsert, onClose }: SessionActionsProps) {
  async function reloadSkills() {
    for (const command of RELOAD_COMMANDS) await api(`${path}/messages`, 'POST', { text: command });
    notify(t('notice.reloadRequested'), 'info');
    await meta.load(true);
  }

  function insertAgent(name: string) {
    onInsert(`@${name} `);
    onClose();
  }

  function end(button: HTMLButtonElement) {
    const mine = currentView();
    if (!confirm(t('model.endConfirm'))) return;
    act(button, async function endSession() {
      await api(`${path}/end`, 'POST', {});
      onClose();
      if (isCurrent(mine)) replaceRoute('#/');
    });
  }

  return (
    <section>
      <h3 className={SECTION_TITLE}>{t('session.title')}</h3>
      <div className={MODELS_PANEL}>
        <button className={LIST_BUTTON} type="button" onClick={event => act(event.currentTarget, reloadSkills)}>
          <span>{t('model.reload')}</span>
          <small className={LIST_BUTTON_HINT}>{RELOAD_COMMANDS.join(t('model.and'))}</small>
        </button>
        {agents.map(function agentButton(agent) {
          return (
            <button key={agent.name} className={LIST_BUTTON} type="button" onClick={() => insertAgent(agent.name)}>
              <span>{agent.name}</span>
              {agent.description ? <small className={LIST_BUTTON_HINT}>{agent.description}</small> : null}
            </button>
          );
        })}
        <button className={`${LIST_BUTTON} text-bad`} type="button" onClick={event => end(event.currentTarget)}>
          <span>{t('model.end')}</span>
        </button>
      </div>
    </section>
  );
}
