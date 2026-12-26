<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';

// Full-window overlays that need to point at the page underneath. Settings
// forms and ordinary confirmations continue to use SettingsDialog.
defineProps<{ title: string }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement | null>(null);

onMounted(() => {
  const el = dialog.value!;
  if (el.showModal) el.showModal();
  else {
    // Older WKWebView builds lack the native dialog API.
    el.setAttribute('open', '');
    el.querySelector('button')?.focus();
  }
});
onBeforeUnmount(() => dialog.value?.close?.());
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      class="ui-dialog"
      role="dialog"
      aria-modal="true"
      :aria-label="title"
      @click.self="emit('close')"
      @cancel.prevent="emit('close')"
      @keydown.esc.stop.prevent="emit('close')"
    >
      <slot />
    </dialog>
  </Teleport>
</template>

<style scoped>
.ui-dialog {
  position: fixed;
  inset: 0;
  z-index: 130;
  width: 100%;
  height: 100%;
  max-width: none;
  max-height: none;
  margin: 0;
  padding: 0;
  border: none;
  background: transparent;
  overflow: hidden;
}
.ui-dialog::backdrop {
  background: transparent;
}
</style>
