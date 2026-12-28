import { localeStore } from './locale';

type Translation = [ptBR: string, es: string];

// Messages the daemon sends in English (see src/). Anything not listed shows as it came.
const EXACT: Record<string, Translation> = {
  'Conversation summarized to free up context': ['Conversa resumida para liberar contexto', 'Conversación resumida para liberar contexto'],
  'Hidden block': ['Bloco oculto', 'Bloque oculto'],
  'Task notice': ['Aviso de tarefa', 'Aviso de tarea'],
  'Turn interrupted or failed': ['A resposta foi interrompida ou falhou', 'La respuesta se interrumpió o falló'],
  'claude rejected the request': ['O claude recusou o pedido', 'claude rechazó la solicitud'],
  'claude did not answer in time': ['O claude não respondeu a tempo', 'claude no respondió a tiempo'],
  'claude did not apply ultracode to this session': ['O claude não aplicou o ultracode nesta sessão', 'claude no aplicó ultracode a esta sesión'],
  'claude has no stdin': ['O claude está sem entrada (stdin)', 'claude no tiene entrada (stdin)'],
  'claude has no stdout': ['O claude está sem saída (stdout)', 'claude no tiene salida (stdout)'],
  'could not start claude': ['Não foi possível iniciar o claude', 'No se pudo iniciar claude'],
  'Claude does not trust this folder yet: open it once in a terminal and accept the prompt': ['O Claude ainda não confia nesta pasta: abra uma vez no terminal e aceite a pergunta', 'Claude aún no confía en esta carpeta: ábrela una vez en un terminal y acepta la pregunta'],
  'Link already used or expired': ['Link já usado ou vencido', 'Enlace ya usado o caducado'],
  'Device not paired': ['Aparelho não pareado', 'Dispositivo no emparejado'],
  'Device not found': ['Aparelho não encontrado', 'Dispositivo no encontrado'],
  'Origin rejected': ['Origem recusada', 'Origen rechazado'],
  'Upload took too long': ['O envio demorou demais', 'El envío tardó demasiado'],
  'Request body too large': ['Pedido grande demais', 'Solicitud demasiado grande'],
  'could not generate a random number': ['Não foi possível gerar um número aleatório', 'No se pudo generar un número aleatorio'],
  'no randomness': ['Sem gerador aleatório', 'Sin generador aleatorio'],
  'Unknown profile': ['Perfil desconhecido', 'Perfil desconocido'],
  'Profile has no command': ['O perfil não tem comando', 'El perfil no tiene comando'],
  'This profile opens a terminal and takes no first message': ['Este perfil abre um terminal e não aceita primeiro pedido', 'Este perfil abre un terminal y no acepta primer mensaje'],
  'This profile cannot open a session in that folder': ['Este perfil não pode abrir sessão nessa pasta', 'Este perfil no puede abrir una sesión en esa carpeta'],
  'could not read profiles.json': ['Não foi possível ler o profiles.json', 'No se pudo leer profiles.json'],
  'invalid profiles.json': ['profiles.json inválido', 'profiles.json no válido'],
  'Folder does not exist': ['A pasta não existe', 'La carpeta no existe'],
  'The folder must be inside your home directory': ['A pasta precisa estar dentro da sua home', 'La carpeta debe estar dentro de tu directorio personal'],
  'Invalid model': ['Modelo inválido', 'Modelo no válido'],
  'Invalid effort: use low, medium, high, xhigh or max': ['Raciocínio inválido: use low, medium, high, xhigh ou max', 'Razonamiento no válido: usa low, medium, high, xhigh o max'],
  'Mode not allowed: use default or plan': ['Modo não permitido: use default ou plan', 'Modo no permitido: usa default o plan'],
  'Nothing to change': ['Nada para mudar', 'Nada que cambiar'],
  'This device is not subscribed': ['Este aparelho não está com notificações ligadas', 'Este dispositivo no tiene las notificaciones activadas'],
  'Wait a few seconds between tests': ['Espere alguns segundos entre um teste e outro', 'Espera unos segundos entre pruebas'],
  'Push is not available': ['As notificações não estão disponíveis neste computador', 'Las notificaciones no están disponibles en este ordenador'],
  'Push endpoint not allowed': ['Serviço de notificação não permitido', 'Servicio de notificaciones no permitido'],
  'invalid p256dh key': ['Chave de notificação inválida', 'Clave de notificación no válida'],
  'invalid auth secret': ['Segredo de notificação inválido', 'Secreto de notificación no válido'],
  'Session not found': ['Sessão não encontrada', 'Sesión no encontrada'],
  'Session ended': ['Sessão encerrada', 'Sesión terminada'],
  'Invalid session': ['Sessão inválida', 'Sesión no válida'],
  'Request already answered or unknown': ['Pedido já respondido ou desconhecido', 'Solicitud ya respondida o desconocida'],
  'Terminal or unknown session: read-only': ['Sessão do terminal ou desconhecida: só leitura', 'Sesión del terminal o desconocida: solo lectura'],
  'This session is already being resumed': ['Esta sessão já está sendo retomada', 'Esta sesión ya se está retomando'],
  'The bridge for this session is not active': ['A ponte desta sessão não está ativa', 'El puente de esta sesión no está activo'],
  'The session did not receive the request: nothing was sent': ['A sessão não recebeu o pedido: nada foi enviado', 'La sesión no recibió la solicitud: no se envió nada'],
  'Too many images in one message': ['Imagens demais numa mensagem', 'Demasiadas imágenes en un mensaje'],
  'Empty message': ['Mensagem vazia', 'Mensaje vacío'],
  'Text contains a control character': ['O texto tem um caractere de controle', 'El texto contiene un carácter de control'],
  'Only PNG, JPEG, GIF or WebP images are accepted': ['Só são aceitas imagens PNG, JPEG, GIF ou WebP', 'Solo se aceptan imágenes PNG, JPEG, GIF o WebP'],
  'Invalid image': ['Imagem inválida', 'Imagen no válida'],
  'image unavailable': ['Imagem indisponível', 'Imagen no disponible'],
  'The image expired: send it again': ['A imagem venceu: envie de novo', 'La imagen caducó: envíala de nuevo'],
  'Images can only be sent to an agent': ['Imagens só podem ser enviadas a um agente', 'Las imágenes solo se pueden enviar a un agente'],
  'Voice is not set up on this computer': ['A voz não está configurada neste computador', 'La voz no está configurada en este ordenador'],
  'Unsupported audio format': ['Formato de áudio não aceito', 'Formato de audio no admitido'],
  'Another recording is being transcribed: try again': ['Outra gravação está sendo transcrita: tente de novo', 'Se está transcribiendo otra grabación: inténtalo de nuevo'],
  'The transcription took too long': ['A transcrição demorou demais', 'La transcripción tardó demasiado'],
  'could not run the transcriber': ['Não foi possível rodar o transcritor', 'No se pudo ejecutar el transcriptor'],
  'The transcription failed: see the daemon log': ['A transcrição falhou: veja o registro do serviço', 'La transcripción falló: revisa el registro del servicio'],
  'No speech was recognized': ['Nenhuma fala foi reconhecida', 'No se reconoció ninguna voz'],
  "This is the server's own pane": ['Este é o painel do próprio servidor', 'Este es el panel del propio servidor'],
  'Pane not found': ['Painel não encontrado', 'Panel no encontrado'],
  'A request is open: answer it from the Screen view': ['Há um pedido aberto: responda pela Tela', 'Hay una solicitud abierta: responde desde la Pantalla'],
  'A request is open: answer it on the computer': ['Há um pedido aberto: responda no computador', 'Hay una solicitud abierta: responde en el ordenador'],
  'Unknown state for this Claude: use the keys in the Screen view': ['Estado desconhecido deste Claude: use as teclas na Tela', 'Estado desconocido de este Claude: usa las teclas en la Pantalla'],
  'This program does not accept pasted text: use the keys in the Screen view': ['Este programa não aceita texto colado: use as teclas na Tela', 'Este programa no acepta texto pegado: usa las teclas en la Pantalla'],
  'Send one line at a time to this program': ['Envie uma linha por vez a este programa', 'Envía una línea a la vez a este programa'],
  'The screen changed while sending: check the Screen view': ['A tela mudou durante o envio: confira na Tela', 'La pantalla cambió durante el envío: revisa la Pantalla'],
  'Key not allowed': ['Tecla não permitida', 'Tecla no permitida'],
  'could not run tmux': ['Não foi possível rodar o tmux', 'No se pudo ejecutar tmux'],
  'tmux rejected the text': ['O tmux recusou o texto', 'tmux rechazó el texto'],
  'tmux returned no pane': ['O tmux não devolveu um painel', 'tmux no devolvió un panel'],
  'tmux has no stdin': ['O tmux está sem entrada (stdin)', 'tmux no tiene entrada (stdin)'],
  'XDG_RUNTIME_DIR is not set': ['XDG_RUNTIME_DIR não está definida', 'XDG_RUNTIME_DIR no está definida'],
  'could not read the session environment': ['Não foi possível ler o ambiente da sessão', 'No se pudo leer el entorno de la sesión'],
  'could not read the session arguments': ['Não foi possível ler os argumentos da sessão', 'No se pudieron leer los argumentos de la sesión'],
  'session has no command line': ['A sessão não tem linha de comando', 'La sesión no tiene línea de comandos'],
  'No claude profile matches this session: configure profiles.json': ['Nenhum perfil claude corresponde a esta sessão: configure o profiles.json', 'Ningún perfil claude corresponde a esta sesión: configura profiles.json'],
  'could not run kill': ['Não foi possível rodar o kill', 'No se pudo ejecutar kill'],
  'Could not end the original session': ['Não foi possível encerrar a sessão original', 'No se pudo cerrar la sesión original'],
  'The original session did not exit in time: nothing was opened': ['A sessão original não saiu a tempo: nada foi aberto', 'La sesión original no salió a tiempo: no se abrió nada'],
  'Terminal session not found': ['Sessão do terminal não encontrada', 'Sesión del terminal no encontrada'],
  'This conversation is open in more than one process: close the extra ones first': ['Esta conversa está aberta em mais de um processo: feche os outros antes', 'Esta conversación está abierta en más de un proceso: cierra los demás primero'],
  "This session is already in the app's tmux": ['Esta sessão já está no tmux do app', 'Esta sesión ya está en el tmux de la app'],
  'The session is waiting for an answer on the computer': ['A sessão está esperando uma resposta no computador', 'La sesión espera una respuesta en el ordenador'],
  'The session is working: wait for it to stop': ['A sessão está trabalhando: espere parar', 'La sesión está trabajando: espera a que pare'],
  'The original session is open: confirm closing it': ['A sessão original está aberta: confirme o fechamento', 'La sesión original está abierta: confirma el cierre'],
  'This session has no saved conversation yet': ['Esta sessão ainda não tem conversa salva', 'Esta sesión aún no tiene conversación guardada'],
  'The session folder no longer exists': ['A pasta da sessão não existe mais', 'La carpeta de la sesión ya no existe'],
};

// Fixed text around a variable part, which is kept as it came.
const PATTERNS: [RegExp, ...Translation][] = [
  [/^Hidden block: (.*)$/s, 'Bloco oculto: $1', 'Bloque oculto: $1'],
  [/^Task notice: (.*)$/s, 'Aviso de tarefa: $1', 'Aviso de tarea: $1'],
  [/^Message from another agent: (.*)$/s, 'Mensagem de outro agente: $1', 'Mensaje de otro agente: $1'],
  [/^Output: (.*)$/s, 'Saída: $1', 'Salida: $1'],
  [/^The session uses option (\S+), which the app cannot carry over: resume it in a terminal$/, 'A sessão usa a opção $1, que o app não consegue manter: retome no terminal', 'La sesión usa la opción $1, que la app no puede conservar: retómala en un terminal'],
  [/^The session uses (.+), which the profile does not set: resume it in a terminal$/, 'A sessão usa $1, que o perfil não define: retome no terminal', 'La sesión usa $1, que el perfil no define: retómala en un terminal'],
  [/^The original session was ended but tmux failed: resume with --resume (.*)$/s, 'A sessão original foi encerrada, mas o tmux falhou: retome com --resume $1', 'La sesión original se cerró, pero tmux falló: retómala con --resume $1'],
  [/^claude did not apply effort (\S+) to this session$/, 'O claude não aplicou o raciocínio $1 nesta sessão', 'claude no aplicó el razonamiento $1 a esta sesión'],
  [/^Limit of (\d+) sessions opened by the app$/, 'Limite de $1 sessões abertas pelo app', 'Límite de $1 sesiones abiertas por la app'],
  [/^Secret file for (.+?) is missing(: .*)?$/s, 'Falta o arquivo de segredo de $1$2', 'Falta el archivo secreto de $1$2'],
  [/^Secret file for (.+) is empty$/, 'O arquivo de segredo de $1 está vazio', 'El archivo secreto de $1 está vacío'],
  [/^Profile (.+): type claude needs a command$/, 'Perfil $1: o tipo claude precisa de um comando', 'Perfil $1: el tipo claude necesita un comando'],
  [/^Profile (.+): invalid variable name$/, 'Perfil $1: nome de variável inválido', 'Perfil $1: nombre de variable no válido'],
  [/^Invalid profile id \(use a-z, 0-9, - and _, up to (\d+)\)$/, 'Id de perfil inválido (use a-z, 0-9, - e _, até $1)', 'Id de perfil no válido (usa a-z, 0-9, - y _, hasta $1)'],
];

// The daemon chains errors as "context: cause".
const CONTEXTS = ['could not run tmux', 'The transcription took too long', 'could not run the transcriber', 'image unavailable', 'could not read profiles.json', 'invalid profiles.json', 'Folder does not exist', 'could not start claude', 'could not run kill', 'could not read the session environment', 'could not read the session arguments', 'The session folder no longer exists', 'could not generate a random number', 'no randomness', 'Invalid session', 'Profile has no command', 'XDG_RUNTIME_DIR is not set', 'Session ended', 'tmux has no stdin'];

const LIMIT_NAMES: Record<string, Translation> = {
  'Claude, 5 hours': ['Claude, 5 horas', 'Claude, 5 horas'],
  'Claude, week': ['Claude, semana', 'Claude, semana'],
};

const LIMIT_SUFFIXES: [string, ...Translation][] = [
  [', personal, day', ', pessoal, dia', ', personal, día'],
  [', personal, week', ', pessoal, semana', ', personal, semana'],
];

function column(): 0 | 1 | null {
  const locale = localeStore.get();
  if (locale === 'en') return null;
  return locale === 'pt-BR' ? 0 : 1;
}

export function serverText(text: string): string {
  const index = column();
  if (index === null) return text;
  if (Object.hasOwn(EXACT, text)) return EXACT[text][index];
  for (const [pattern, ...translations] of PATTERNS) {
    if (pattern.test(text)) return text.replace(pattern, translations[index]);
  }
  const context = CONTEXTS.find(head => text.startsWith(`${head}: `));
  if (context) return `${EXACT[context][index]}${text.slice(context.length)}`;
  return text;
}

export function limitName(name: string) {
  const index = column();
  if (index === null) return name;
  if (Object.hasOwn(LIMIT_NAMES, name)) return LIMIT_NAMES[name][index];
  for (const [suffix, ...translations] of LIMIT_SUFFIXES) {
    if (name.endsWith(suffix)) return `${name.slice(0, -suffix.length)}${translations[index]}`;
  }
  return name;
}

// Only the marker the daemon puts before a sent message; the rest of the message is never touched.
export function imagesMarker(text: string) {
  const index = column();
  if (index === null) return text;
  const label = ['imagens', 'imágenes'][index];
  return text.replace(/^\[images: (\d+)\](?=\n)/, `[${label}: $1]`);
}
