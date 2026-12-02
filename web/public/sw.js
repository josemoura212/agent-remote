const TEXTS = {
  en: {
    waiting: ['Waiting for you', 'A session needs your answer.'],
    finished: ['Session finished', 'A session finished its work.'],
    ended: ['Session ended', 'A session was closed.'],
    stuck: ['Session stuck', 'A session stopped responding.'],
    message: ['Message from the agent', 'A session sent you a message.'],
    test: ['Test notification', 'Notifications are working.'],
  },
  'pt-BR': {
    waiting: ['Esperando por você', 'Uma sessão precisa da sua resposta.'],
    finished: ['Sessão concluída', 'Uma sessão terminou o trabalho.'],
    ended: ['Sessão encerrada', 'Uma sessão foi fechada.'],
    stuck: ['Sessão travada', 'Uma sessão parou de responder.'],
    message: ['Mensagem do agente', 'Uma sessão mandou um recado.'],
    test: ['Notificação de teste', 'As notificações estão funcionando.'],
  },
  es: {
    waiting: ['Esperando por ti', 'Una sesión necesita tu respuesta.'],
    finished: ['Sesión terminada', 'Una sesión terminó su trabajo.'],
    ended: ['Sesión cerrada', 'Se cerró una sesión.'],
    stuck: ['Sesión bloqueada', 'Una sesión dejó de responder.'],
    message: ['Mensaje del agente', 'Una sesión te envió un mensaje.'],
    test: ['Notificación de prueba', 'Las notificaciones funcionan.'],
  },
};

function isText(value) {
  return typeof value === 'string' && value.trim() !== '';
}

function readPayload(event) {
  try {
    const data = event.data ? event.data.json() : null;
    return data && typeof data === 'object' ? data : {};
  } catch {
    return {};
  }
}

self.addEventListener('push', function onPush(event) {
  const payload = readPayload(event);
  const texts = Object.hasOwn(TEXTS, payload.lang) ? TEXTS[payload.lang] : TEXTS.en;
  const kind = Object.hasOwn(texts, payload.kind) ? payload.kind : 'message';
  const [fallbackTitle, fallbackBody] = texts[kind];
  const sent = kind === 'message';
  const title = sent && isText(payload.title) ? payload.title.slice(0, 80) : fallbackTitle;
  const body = sent && isText(payload.body) ? payload.body.slice(0, 300) : fallbackBody;
  const url = typeof payload.url === 'string' && payload.url.startsWith('/#/') ? payload.url : '/';
  event.waitUntil(
    self.registration.showNotification(title, { body, icon: '/icon-180.png', data: { url } }),
  );
});

self.addEventListener('notificationclick', function onClick(event) {
  event.notification.close();
  const stored = event.notification.data && event.notification.data.url;
  const url = typeof stored === 'string' && stored.startsWith('/#/') ? stored : '/';
  const target = new URL(url, self.location.origin).href;
  event.waitUntil(openTarget(target));
});

async function openTarget(target) {
  const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
  for (const client of windows) {
    try {
      const focused = await client.focus();
      if ('navigate' in focused) await focused.navigate(target);
      return;
    } catch {
      continue;
    }
  }
  await self.clients.openWindow(target);
}
