import { useLayoutEffect, useRef } from 'react';
import { Icon } from '../../components/Icon';
import { t } from '../../i18n';
import type { Shrunk } from './image';

const THUMB = 'relative size-16 flex-none overflow-hidden rounded-12 border border-line3 [&>canvas]:size-full [&>canvas]:object-cover';

interface ThumbsProps {
  images: Shrunk[];
  onRemove: (image: Shrunk) => void;
}

// The canvas goes straight to the screen: the CSP rejects data: or blob: thumbnails.
function Thumb({ image, onRemove }: { image: Shrunk; onRemove: (image: Shrunk) => void }) {
  const button = useRef<HTMLButtonElement>(null);
  useLayoutEffect(function mountCanvas() {
    button.current!.prepend(image.canvas);
    return () => image.canvas.remove();
  }, [image]);
  return (
    <button ref={button} className={THUMB} type="button" aria-label={t('composer.removeImage')} onClick={() => onRemove(image)}>
      <span className="absolute top-0.75 right-0.75 grid size-5 place-items-center rounded-full bg-shade"><Icon name="close" size={12} width={2.6} /></span>
    </button>
  );
}

export function Thumbs({ images, onRemove }: ThumbsProps) {
  return (
    <div className="flex gap-2 overflow-x-auto px-1 pt-1.5 pb-0.5" hidden={!images.length}>
      {images.map(image => <Thumb key={image.id} image={image} onRemove={onRemove} />)}
    </div>
  );
}
