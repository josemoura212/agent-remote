import { useRef, useState } from 'react';
import { shrink, type Shrunk } from './image';

const MAX_IMAGES = 4;

export function useAttachments() {
  const [images, setImages] = useState<Shrunk[]>([]);
  const current = useRef(images);

  function update(next: Shrunk[]) {
    current.current = next;
    setImages(next);
  }

  async function add(picker: HTMLInputElement) {
    const files = [...picker.files!].slice(0, MAX_IMAGES - current.current.length);
    picker.value = '';
    const added: Shrunk[] = [];
    try {
      for (const file of files) added.push(await shrink(file));
    } finally {
      update([...current.current, ...added]);
    }
  }

  function remove(sent: Shrunk[]) {
    update(current.current.filter(image => !sent.includes(image)));
  }

  return { images, current, add, remove };
}
