<template>
  <img
    v-if="src"
    :src="src"
    :alt="alt"
    :class="$attrs.class"
    @click="emit('click', $event)"
  />
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { api } from '../api';

const props = withDefaults(defineProps<{
  path: string | null;
  alt?: string;
  thumbnail?: boolean;
}>(), {
  alt: '',
  thumbnail: false,
});

const emit = defineEmits<{
  (event: 'click', value: MouseEvent): void;
}>();

const src = ref<string | null>(null);
const isTauriRuntime = () =>
  typeof window !== 'undefined' &&
  ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);

watch(
  () => [props.path, props.thumbnail] as const,
  async ([path, thumbnail]) => {
    src.value = null;
    if (!path) return;
    if (!isTauriRuntime() || path.startsWith('data:')) {
      src.value = path;
      return;
    }
    try {
      src.value = await api.getCover(path, thumbnail);
    } catch (error) {
      console.error('Failed to load cover:', error);
    }
  },
  { immediate: true },
);
</script>
