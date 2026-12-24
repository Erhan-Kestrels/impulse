<script setup lang="ts">
import { TwButton, TwIconTile, TwListRow } from '@tweak/ui';
import { computed } from 'vue';

import type { Collection } from '@/api';
import { useT } from '@/i18n/texts';

import { glyphOf, toneOf } from '../model/collections';

/** The chosen collection over its mods, and turning it on or off. */
const props = defineProps<{ collection: Collection; on: boolean; live: boolean }>();
defineEmits<{ activate: [on: boolean] }>();

const t = useT();
const tone = computed(() => toneOf(props.collection.color));
const sets = computed(() => props.collection.mods.some(([, value]) => value !== null));
</script>

<template>
    <TwListRow :title="collection.name" flush class="bg-tone-soft" :data-tone="tone">
        <template #leading><TwIconTile :icon="glyphOf(collection.icon)" :tone size="sm" /></template>
        <template #actions>
            <TwButton
                :variant="on ? 'outline' : 'solid'"
                :tone="on ? 'neutral' : 'accent'"
                :label="on ? t('panel-collections-off') : t('panel-collections-activate')"
                :disabled="!live || !(on || sets)"
                @click="$emit('activate', !on)" />
        </template>
    </TwListRow>
</template>
