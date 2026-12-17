import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type { StorageLocations, UpdateStorageLocationsPayload } from '../types';

const isTauriRuntime = () =>
  typeof window !== 'undefined' &&
  ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);

const mockLocations: StorageLocations = { db_dir: '', covers_dir: '' };

export const storageApi = {
  getStorageLocations: (): Promise<StorageLocations> => {
    if (isTauriRuntime()) return invoke<StorageLocations>('api_get_storage_locations');
    return Promise.resolve({ ...mockLocations });
  },

  updateStorageLocations: (
    payload: UpdateStorageLocationsPayload,
  ): Promise<StorageLocations> => {
    if (isTauriRuntime()) {
      return invoke<StorageLocations>('api_update_storage_locations', { payload });
    }
    mockLocations.db_dir = payload.db_dir ?? '';
    mockLocations.covers_dir = payload.covers_dir ?? '';
    return Promise.resolve({ ...mockLocations });
  },

  selectDirectory: async (title: string, defaultPath?: string): Promise<string | null> => {
    if (!isTauriRuntime()) return null;
    const selected = await open({
      directory: true,
      multiple: false,
      title,
      defaultPath,
    });
    return typeof selected === 'string' ? selected : null;
  },
};
