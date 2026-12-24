<script setup lang="ts">
import { TwBadge, TwButton, TwChipRow } from '@tweak/ui';

import type { Collection } from '@/api';
import { useT } from '@/i18n/texts';

import { glyphOf, toneOf } from '../model/collections';

/** The collections as filters of the list, one at a time; `on` is the one turned on. */
defineProps<{ collections: Collection[]; on: number | null }>();
const chosen = defineModel<number | null>({ required: true });

const t = useT();
</script>

<template>
    <TwChipRow>
        <TwButton
            :variant="chosen === null ? 'soft' : 'outline'"
            :label="t('panel-collections-all')"
            :aria-pressed="chosen === null"
            @click="chosen = null" />
        <TwButton
            v-for="{ id, name, icon, color } in collections"
            :key="id"
            variant="outline"
            :tone="toneOf(color)"
            :icon="glyphOf(icon)"
            :solid="false"
            :pressed="chosen === id"
            @click="chosen = chosen === id ? null : id">
            {{ name }}
            <TwBadge v-if="on === id" tone="accent" :label="t('panel-on')" />
        </TwButton>
    </TwChipRow>
</template>
