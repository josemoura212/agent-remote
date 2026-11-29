let folders: string[] = [];

export function knownFolders() {
  return folders;
}

export function rememberFolders(next: string[]) {
  folders = next;
}
