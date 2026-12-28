import { useEffect, useState } from 'react';
import { t } from '../../i18n';
import { MAX_MS } from './useVoice';

const SAMPLE_MS = 100;
const BARS = 28;
const SILENT_AFTER_MS = 3000;
const HEARD_LEVEL = 0.12;

function clock(ms: number) {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

function levelOf(analyser: AnalyserNode, samples: Float32Array<ArrayBuffer>) {
  analyser.getFloatTimeDomainData(samples);
  const power = samples.reduce((sum, sample) => sum + sample * sample, 0) / samples.length;
  // Square root of the RMS: normal speech is quiet and would barely move a linear bar.
  return Math.min(1, Math.sqrt(Math.sqrt(power)) * 1.6);
}

function Recording({ stream }: { stream: MediaStream }) {
  const [elapsed, setElapsed] = useState(0);
  const [levels, setLevels] = useState<number[]>(() => Array(BARS).fill(0));
  const [silent, setSilent] = useState(false);

  useEffect(function listen() {
    const context = new AudioContext();
    const analyser = context.createAnalyser();
    const samples = new Float32Array(analyser.fftSize);
    context.createMediaStreamSource(stream).connect(analyser);
    context.resume().catch(() => undefined);
    const started = performance.now();
    let heardAt = started;
    const timer = setInterval(function sample() {
      const now = performance.now();
      const level = levelOf(analyser, samples);
      // A suspended context reads zero even with the microphone working: it must not claim silence.
      if (level > HEARD_LEVEL || context.state !== 'running') heardAt = now;
      setElapsed(now - started);
      setLevels(current => [...current.slice(1), level]);
      setSilent(now - heardAt > SILENT_AFTER_MS);
    }, SAMPLE_MS);
    return function stop() {
      clearInterval(timer);
      context.close();
    };
  }, [stream]);

  return (
    <>
      <span className="size-2.5 flex-none animate-pulse rounded-full bg-bad motion-reduce:animate-none" />
      <span className={silent ? 'text-warn' : ''} role="status">{t(silent ? 'voice.silent' : 'voice.recording')}</span>
      <span className="flex h-6 min-w-0 flex-1 items-center justify-end gap-0.5 overflow-hidden" aria-hidden="true">
        {levels.map((level, index) => <i key={index} className="w-0.75 flex-none rounded-3 bg-bad" style={{ height: `${Math.max(12, level * 100)}%` }} />)}
      </span>
      <span className="flex-none font-mono text-13 tabular-nums">{clock(elapsed)}<span className="text-muted"> / {clock(MAX_MS)}</span></span>
    </>
  );
}

export function VoiceStatus({ stream, working }: { stream: MediaStream | undefined; working: boolean }) {
  if (!stream && !working) return null;
  return (
    <div className="flex h-10 items-center gap-2.5 px-2.5 text-14 text-fg">
      {stream ? <Recording stream={stream} /> : <span className="animate-pulse text-muted motion-reduce:animate-none" role="status">{t('voice.working')}</span>}
    </div>
  );
}
