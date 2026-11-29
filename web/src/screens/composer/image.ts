import { t } from '../../i18n';

const IMAGE_SIDE = 2048;

export interface Shrunk {
  id: number;
  canvas: HTMLCanvasElement;
  blob: Blob;
}

let nextId = 0;

// Shrinks on the device: iPhone photos exceed the upload limit, and the canvas drops the metadata.
export async function shrink(file: File): Promise<Shrunk> {
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, IMAGE_SIDE / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(bitmap.width * scale);
  canvas.height = Math.round(bitmap.height * scale);
  const context = canvas.getContext('2d')!;
  context.fillStyle = '#fff';
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/jpeg', 0.85));
  if (!blob) throw new Error(t('error.image'));
  nextId += 1;
  return { id: nextId, canvas, blob };
}
