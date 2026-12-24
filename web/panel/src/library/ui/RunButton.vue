<script setup lang="ts">
import { TwButton } from '@tweak/ui';
import { computed, ref, shallowRef, watch } from 'vue';

import type { Game } from '@/api';
import { useT } from '@/i18n/texts';
import { isRunning, type Run } from '@/session/state';
import { send } from '@/session/store';
import ConfirmDialog from '@/shared/ConfirmDialog.vue';
import { hapticTap } from '@/shared/haptics';

const props = defineProps<{ game: Game; run: Run | null; online: boolean; square?: boolean; size?: 'lg' }>();
const t = useT();
const current = computed(() => props.run?.game === props.game.game ? props.run : null);
const stoppable = computed(() => isRunning(current.value, props.game));
const cancel = computed(() => current.value?.state === 'starting');
const confirming = ref(false);
// Kept past the answer: the dialog is still on its way out.
const asked = shallowRef<Run>();
watch([current, () => props.online], () => { confirming.value = false; });

function act(): void {
    const run = current.value;
    if (!run || !props.online) return;
    hapticTap();
    if (stoppable.value && run.run !== null) send({ type: 'stop', run: run.run });
    else if (run.conflict) {
        asked.value = run;
        confirming.value = true;
    } else send({ type: 'start', sheet: run.sheet, acknowledged: false });
}

function confirm(): void {
    const sheet = asked.value?.sheet;
    if (confirming.value && sheet !== undefined && sheet === current.value?.sheet && props.online)
        send({ type: 'start', sheet, acknowledged: true });
}
</script>

<template>
    <TwButton
        v-if="current?.state === 'stopping'"
        variant="outline"
        :size :square loading
        :label="square ? undefined : t('panel-run-stopping')"
        :aria-label="t('panel-run-stopping')" />
    <TwButton
        v-else-if="stoppable"
        variant="outline"
        tone="danger"
        :size :square
        icon="icon-[lucide--square]"
        solid
        :label="square ? undefined : cancel ? t('panel-cancel') : t('panel-run-stop')"
        :aria-label="cancel ? t('panel-cancel') : t('panel-game-stop')"
        :disabled="!online"
        @click="act" />
    <TwButton
        v-else
        :variant="square ? 'outline' : 'solid'"
        :tone="square ? 'neutral' : 'accent'"
        :size :square
        icon="icon-[lucide--play]"
        solid
        :label="square ? undefined : game.live ? t('panel-run-attach') : t('panel-run-start')"
        :aria-label="game.live ? t('panel-run-attach') : t('panel-game-start')"
        :disabled="!online || !current || game.blocked !== null"
        @click="act" />
    <ConfirmDialog v-if="asked?.conflict" v-model:open="confirming" :title="asked.conflict.title"
        :description="asked.conflict.body" :confirm="asked.conflict.confirm" @confirm="confirm" />
</template>
