import { Icon, type IconName } from './Icon';

interface IconButtonProps {
  label: string;
  icon: IconName;
  onClick: () => void;
  extra?: string;
}

export function IconButton({ label, icon, onClick, extra = '' }: IconButtonProps) {
  return (
    <button className={`grid size-11 flex-none place-items-center rounded-14 ${extra}`} type="button" aria-label={label} onClick={onClick}>
      <Icon name={icon} size={20} width={2.2} />
    </button>
  );
}
