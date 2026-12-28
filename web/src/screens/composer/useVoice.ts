import { useEffect, useRef, useState } from 'react';
import { transcribe } from '../../api/client';
import { t } from '../../i18n';
import { warnError } from '../../lib/notices';

export const MAX_MS = 5 * 60 * 1000;
const BITS_PER_SECOND = 32_000;

type Phase = 'idle' | 'recording' | 'working';

export function useVoice(onText: (text: string) => void) {
  const [phase, setPhase] = useState<Phase>('idle');
  const [stream, setStream] = useState<MediaStream>();
  const recorder = useRef<MediaRecorder>(null);
  const mounted = useRef(true);
  const running = useRef(false);
  const deliver = useRef(onText);
  deliver.current = onText;

  useEffect(function releaseOnLeave() {
    mounted.current = true;
    return function release() {
      mounted.current = false;
      if (recorder.current?.state === 'recording') recorder.current.stop();
    };
  }, []);

  async function record(): Promise<Blob> {
    // Without HTTPS the browser hides mediaDevices.
    const stream = await navigator.mediaDevices?.getUserMedia({ audio: true }).catch(() => undefined);
    if (!stream) throw new Error(t('error.microphone'));
    try {
      if (!mounted.current) return new Blob();
      const active = new MediaRecorder(stream, { audioBitsPerSecond: BITS_PER_SECOND });
      const chunks: Blob[] = [];
      active.ondataavailable = event => chunks.push(event.data);
      const stopped = new Promise(resolve => { active.onstop = resolve; });
      active.start();
      recorder.current = active;
      setPhase('recording');
      setStream(stream);
      const limit = setTimeout(() => active.state === 'recording' && active.stop(), MAX_MS);
      await stopped;
      clearTimeout(limit);
      return new Blob(chunks, { type: active.mimeType });
    } finally {
      setStream(undefined);
      stream.getTracks().forEach(track => track.stop());
    }
  }

  async function toggle() {
    if (recorder.current?.state === 'recording') {
      recorder.current.stop();
      return;
    }
    // The permission prompt may stay open: a second tap must not start another recording.
    if (running.current) return;
    running.current = true;
    try {
      const audio = await record();
      if (!mounted.current || !audio.size) return;
      setPhase('working');
      const text = await transcribe(audio);
      if (mounted.current) deliver.current(text);
    } catch (error) {
      warnError(error);
    } finally {
      running.current = false;
      setPhase('idle');
    }
  }

  return { phase, stream, toggle };
}
