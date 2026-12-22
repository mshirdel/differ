import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

export async function listenForDroppedFiles(onPaths: (paths: string[]) => void) {
  const unlisten = await getCurrentWebviewWindow().onDragDropEvent((event) => {
    if (event.payload.type === 'drop') onPaths(event.payload.paths);
  });
  return unlisten;
}
