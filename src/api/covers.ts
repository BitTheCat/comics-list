import { invoke } from '@tauri-apps/api/core';

const isTauriRuntime = () =>
  typeof window !== 'undefined' &&
  ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);

export const coversApi = {
  saveCover: (dataUrl: string): Promise<string> => {
    if (isTauriRuntime()) return invoke<string>('api_save_cover', { dataUrl });
    return Promise.resolve(dataUrl);
  },
  getCover: (fileName: string, thumbnail = false): Promise<string> => {
    if (fileName.startsWith('data:')) return Promise.resolve(fileName);
    if (isTauriRuntime()) {
      return invoke<string>('api_get_cover', { fileName, thumbnail });
    }
    return Promise.resolve(fileName);
  },
};
