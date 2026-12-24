<script setup lang="ts">
import { TwIcon } from '@tweak/ui';
import { computed } from 'vue';

import type { Collection } from '@/api';
import { useT } from '@/i18n/texts';
import { useWide } from '@/shared/wide';

import { glyphOf, toneOf } from '../model/collections';

/** The collections a row is in: their glyphs, the last place counting those past the room. */
const props = defineProps<{ collections: Collection[] }>();

const t = useT();
const wide = useWide();
const names = computed(() => props.collections.map(({ name }) => name).join(', '));
const shown = computed(() => {
    const most = wide.value ? 3 : 2;
    return props.collections.length > most ? props.collections.slice(0, most - 1) : props.collections;
});
const more = computed(() => props.collections.length - shown.value.length);
</script>

<template>
    <span role="img" :aria-label="t('panel-cheat-collections', { names })" :title="names" class="flex shrink-0 items-center gap-u-1">
        <TwIcon v-for="{ id, icon, color } in shown" :key="id" :name="glyphOf(icon)" :tone="toneOf(color)" class="size-3.5" />
        <span v-if="more" class="type-meta tabular-nums text-fg-3">+{{ more }}</span>
    </span>
</template>
