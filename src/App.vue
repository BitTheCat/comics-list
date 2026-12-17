<template>
  <div id="app" class="p-4">
    <header class="mb-4 flex items-center justify-between">
      <div class="flex items-center gap-3">
        <img
          :src="logoUrl"
          alt=""
          class="h-10 w-10 rounded-lg"
        />
        <div class="flex flex-col">
          <h1 class="text-2xl font-bold leading-none">{{ t('app_title') }}</h1>
          <span class="text-xs text-muted leading-none">{{ t('app_subtitle') }}</span>
        </div>
      </div>

      <button class="btn btn-sm" type="button" @click="showSettings = true">
        <Settings2 :size="16" />
        {{ t('settings_open') }}
      </button>
    </header>

    <RouterView />

    <Modal
      v-model="showSettings"
      :title="t('settings_title')"
      :submit-label="t('common_save')"
      :cancel-label="t('common_close')"
      @submit="saveSettings"
    >
      <div class="space-y-4">
        <label class="form-group">
          <span class="label">{{ t('settings_language') }}</span>
          <select
            class="select w-full"
            :value="locale"
            @change="onLocaleChange"
          >
            <option
              v-for="option in availableLocales"
              :key="option.value"
              :value="option.value"
            >
              {{ option.label }}
            </option>
          </select>
        </label>

        <div class="form-group">
          <span class="label">{{ t('settings_theme') }}</span>
          <button class="btn btn-primary" type="button" @click="toggleTheme">
            <Sun v-if="theme === 'light'" :size="16" />
            <Moon v-else :size="16" />
            {{ theme === 'light' ? t('settings_theme_light') : t('settings_theme_dark') }}
          </button>
        </div>

        <div class="form-group">
          <label for="settings-db-dir" class="label">{{ t('settings_db_path') }}</label>
          <div class="flex gap-2">
            <input
              id="settings-db-dir"
              class="input input-bordered min-w-0 flex-1"
              :value="settingsForm.db_dir ?? storageLocations?.db_dir ?? t('settings_path_placeholder')"
              readonly
            />
            <button class="btn" type="button" :disabled="!isDesktop" @click="chooseDbDirectory">
              {{ t('settings_choose_folder') }}
            </button>
            <button
              v-if="settingsForm.db_dir"
              class="btn"
              type="button"
              :aria-label="t('settings_reset_folder')"
              @click="settingsForm.db_dir = null"
            >
              {{ t('settings_reset_folder') }}
            </button>
          </div>
        </div>

        <div class="form-group">
          <label for="settings-covers-dir" class="label">{{ t('settings_covers_dir') }}</label>
          <div class="flex gap-2">
            <input
              id="settings-covers-dir"
              class="input input-bordered min-w-0 flex-1"
              :value="settingsForm.covers_dir ?? storageLocations?.covers_dir ?? t('settings_path_placeholder')"
              readonly
            />
            <button class="btn" type="button" :disabled="!isDesktop" @click="chooseCoversDirectory">
              {{ t('settings_choose_folder') }}
            </button>
            <button
              v-if="settingsForm.covers_dir"
              class="btn"
              type="button"
              :aria-label="t('settings_reset_folder')"
              @click="settingsForm.covers_dir = null"
            >
              {{ t('settings_reset_folder') }}
            </button>
          </div>
        </div>

        <label class="flex items-start gap-3">
          <input v-model="settingsForm.move_existing" class="checkbox mt-1" type="checkbox" />
          <span>
            <span class="label">{{ t('settings_move_existing') }}</span>
            <span class="text-xs text-muted">{{ t('settings_move_hint') }}</span>
          </span>
        </label>
        <p class="text-xs text-muted">{{ t('settings_path_hint') }}</p>
        <p v-if="!isDesktop" class="text-xs text-warning">{{ t('settings_folder_dialog_desktop_only') }}</p>
      </div>
    </Modal>

    <ToastContainer />
  </div>
</template>

<script lang="ts" setup>
import { Moon, Settings2, Sun } from '@lucide/vue';
import { ref, watch } from 'vue';
import { api } from './api';
import logoUrl from './assets/logo.png';
import Modal from './components/Modal.vue';
import ToastContainer from './components/ToastContainer.vue';
import { useTheme } from './composables/useTheme';
import { useToast } from './composables/useToast';
import { useI18n } from './i18n/useI18n';
import type { Locale } from './i18n/messages';
import type { StorageLocations } from './types';

const showSettings = ref(false);
const settingsForm = ref({
  db_dir: null as string | null,
  covers_dir: null as string | null,
  move_existing: true,
});
const storageLocations = ref<StorageLocations | null>(null);
const isDesktop = typeof window !== 'undefined' &&
  ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);
const { showToast } = useToast();

const { theme, toggleTheme } = useTheme();
const { locale, setLocale, t, availableLocales } = useI18n();

// Theme and language apply (and persist) immediately; paths are saved on submit.
watch(showSettings, async (open) => {
  if (!open) return;
  try {
    const [config, locations] = await Promise.all([
      api.getConfig(),
      api.getStorageLocations(),
    ]);
    storageLocations.value = locations;
    settingsForm.value = {
      db_dir: config.db_path ? parentDirectory(config.db_path) : null,
      covers_dir: config.covers_dir,
      move_existing: true,
    };
  } catch (error) {
    console.error(error);
  }
});

const parentDirectory = (path: string): string => {
  const normalized = path.replace(/\\/g, '/');
  const separator = normalized.lastIndexOf('/');
  if (separator === 0) return '/';
  if (separator === 2 && /^[a-z]:\//i.test(normalized)) return normalized.slice(0, 3);
  return separator > 0 ? normalized.slice(0, separator) : '';
};

const chooseDbDirectory = async () => {
  try {
    const selected = await api.selectDirectory(
      t('settings_choose_db_folder'),
      settingsForm.value.db_dir ?? storageLocations.value?.db_dir,
    );
    if (selected) settingsForm.value.db_dir = selected;
  } catch (error) {
    console.error(error);
    showToast(String(error), 'error');
  }
};

const chooseCoversDirectory = async () => {
  try {
    const selected = await api.selectDirectory(
      t('settings_choose_covers_folder'),
      settingsForm.value.covers_dir ?? storageLocations.value?.covers_dir,
    );
    if (selected) settingsForm.value.covers_dir = selected;
  } catch (error) {
    console.error(error);
    showToast(String(error), 'error');
  }
};

const saveSettings = async () => {
  try {
    const previousLocations = storageLocations.value;
    const nextLocations = await api.updateStorageLocations({
      db_dir: settingsForm.value.db_dir,
      covers_dir: settingsForm.value.covers_dir,
      move_existing: settingsForm.value.move_existing,
    });
    storageLocations.value = nextLocations;
    const changed = previousLocations != null && (
      previousLocations.db_dir !== nextLocations.db_dir ||
      previousLocations.covers_dir !== nextLocations.covers_dir
    );
    showToast(t('settings_toast_save_success'), 'success');
    showSettings.value = false;
    if (changed && !settingsForm.value.move_existing && isDesktop) {
      window.setTimeout(() => window.location.reload(), 500);
    }
  } catch (error) {
    console.error(error);
    showToast(`${t('settings_toast_save_error')}: ${String(error)}`, 'error');
  }
};

const onLocaleChange = (event: Event) => {
  const value = (event.target as HTMLSelectElement).value;
  if (value === 'it' || value === 'en') setLocale(value as Locale);
};
</script>
