export interface Session {
  id: string;
  source: string;
  pane: number | null;
  cwd: string;
  status: string;
  name?: string;
  kind?: string;
  updatedAt?: number | string;
  bridge?: boolean;
  question?: boolean;
}

export interface SessionList {
  sessions: Session[];
  folders: string[];
  machine: string;
}

export interface Profile {
  id: string;
  label: string;
  type: string;
  folders?: string[];
}

export interface Device {
  id: string;
  name: string;
  createdAt: number | string;
}

export interface UsageLimit {
  name: string;
  leftPercent: number;
  resetsAt?: number | string;
}

export interface Command {
  name: string;
  description?: string;
}

export interface ModelEntry {
  value: string;
  displayName?: string;
}

export interface Meta {
  models: ModelEntry[];
  commands: Command[];
  agents: Command[];
}

export interface PermissionRequest {
  requestId: string;
  name: string;
  args?: Record<string, unknown>;
  input: string;
}

export interface StreamEvent extends PermissionRequest {
  type: string;
  status: string;
  text: string;
  items: string[];
  id: string;
  summary?: string;
  isError?: boolean;
  at?: string | number;
}
