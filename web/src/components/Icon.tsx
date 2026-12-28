const ICONS = {
  mic: ['M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z', 'M5 11a7 7 0 0 0 14 0M12 18v3'],
  plus: ['M12 5v14M5 12h14'],
  back: ['M15 18l-6-6 6-6'],
  chat: ['M4 5h16v11H9l-5 4zM8 9h8M8 12h5'],
  bars: ['M5 19v-7M12 19V5M19 19v-10'],
  sliders: ['M4 7h10M18 7h2M4 17h4M12 17h8', 'M18 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0z', 'M12 17a2 2 0 1 1-4 0 2 2 0 0 1 4 0z'],
  check: ['M5 12l5 5 9-10'],
  close: ['M6 6l12 12M18 6L6 18'],
  down: ['M6 9l6 6 6-6'],
  image: ['M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z', 'M8.5 10.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z', 'M21 15l-5-5-9 9'],
  right: ['M9 6l6 6-6 6'],
  up: ['M12 19V5M6 11l6-6 6 6'],
  star: ['M12 4l2.4 5 5.6.7-4.1 3.8 1.1 5.5-5-2.8-5 2.8 1.1-5.5L4 9.7 9.6 9z'],
  prompt: ['M5 6l6 6-6 6M13 19h7'],
};

export type IconName = keyof typeof ICONS;

interface IconProps {
  name: IconName;
  size?: number;
  width?: number;
}

export function Icon({ name, size = 20, width = 2 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {ICONS[name].map(data => <path key={data} d={data} />)}
    </svg>
  );
}
