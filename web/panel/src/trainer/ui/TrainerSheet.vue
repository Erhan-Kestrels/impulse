<script setup lang="ts">
import { TwButton, TwCallout, TwEmpty, TwIconTile, TwInput, TwSpinner } from '@tweak/ui';
import { computed, reactive, ref, watch } from 'vue';

import { useT } from '@/i18n/texts';
import { type Collections, countMods, type Trainer, type Values } from '@/session/state';
import { send } from '@/session/store';
import ConfirmDialog from '@/shared/ConfirmDialog.vue';
import { useDialogs } from '@/shared/dialogs';
import { useTwoColumns, useWide } from '@/shared/wide';

import { hostsOf, marksOf, rowsOf } from '../model/collections';
import { countRefused } from '../model/refused';
import { columns, countShown, enabled, shownSections } from '../model/sections';
import CheatLines from './CheatLines.vue';
import CollectionChips from './CollectionChips.vue';
import CollectionStrip from './CollectionStrip.vue';

/** The open game's trainer: collections, search and Reset over its sections. */
const props = defineProps<{
    trainer: Trainer;
    collections: Collections | null;
    values: Values | null;
    online: boolean;
    live: boolean;
}>();

const t = useT();
const query = ref('');
// Device-local: what the user opened or closed, by fold key; lost with the page.
const folds = reactive<Record<string, boolean>>({});
// Device-local too: the collection the list is filtered by.
const chosen = ref<number | null>(null);
const collections = computed(() => props.collections?.collections ?? []);
const collection = computed(() => collections.value.find(({ id }) => id === chosen.value) ?? null);
// Deleted on the PC: another may take its id.
watch(collection, (found) => {
    if (!found) chosen.value = null;
});
const filtered = computed(() => query.value.trim() !== '' || collection.value !== null);
// A filter holds every fold open: its updates are not the user's.
function fold(key: string, open: boolean): void {
    if (!filtered.value) folds[key] = open;
}
// The sheet Reset was asked over: if it changed since, the app refuses it.
const asked = ref(props.trainer.sheet);
function askReset(): void {
    asked.value = props.trainer.sheet;
    dialog.value = 'reset';
}
const { open: dialog, model } = useDialogs<'reset'>();
const reset = model('reset');
// Reset off a live run forgets the kept values instead: the question goes with the run.
watch(
    () => props.live,
    (live) => {
        if (!live && dialog.value === 'reset') dialog.value = null;
    },
);

const ready = computed(() => (props.trainer.trainer.state === 'ready' ? props.trainer.trainer : null));
const mods = computed(() => (ready.value ? countMods(ready.value) : 0));
const drafts = reactive(new Map<number, number | string>());
function stage(cheat: number, value: number | string | null | undefined) {
    if (value == null) drafts.delete(cheat);
    else drafts.set(cheat, value);
}
// A staged value may be offscreen when the run stops or the original value changes.
watch([() => props.trainer.sheet, () => props.values, () => props.live], ([sheet, values, live], [old, previous]) => {
    if (sheet !== old || !live) return drafts.clear();
    for (const cheat of drafts.keys()) {
        const row = ready.value?.cheats[cheat];
        const control = row?.control;
        const kept =
            control?.kind === 'number'
                ? control.once || control.add || values?.values[cheat] === drafts.get(cheat) || values?.values[cheat] === previous?.values[cheat]
                : control?.kind === 'text' || (control?.kind === 'selection' && control.apply);
        if (!row || !kept || !enabled(row, cheat, live, values)) drafts.delete(cheat);
    }
});
const hosts = computed(() => (ready.value ? hostsOf(ready.value) : new Map<number, number>()));
const shown = computed(() => {
    const within = collection.value ? rowsOf(hosts.value, collection.value) : undefined;
    return ready.value ? shownSections(ready.value, query.value.trim(), within) : [];
});
// Every row shown is in the chosen one: its own mark would tell nothing.
const marks = computed(() => marksOf(hosts.value, collections.value.filter((one) => one !== collection.value)));
// At rest a collection's rows show what it would set.
const shownValues = computed(() => {
    if (props.live || !props.values || !collection.value) return props.values;
    const kept = new Map(collection.value.mods);
    return { ...props.values, values: props.values.values.map((value, cheat) => kept.get(cheat) ?? value) };
});
function activate(on: boolean): void {
    if (props.collections && collection.value)
        send({ type: 'activate', sheet: props.collections.sheet, collection: collection.value.id, on });
}
const matches = computed(() => countShown(shown.value));
const refused = computed(() => (ready.value ? countRefused(ready.value, props.values) : 0));
const wide = useWide();
const two = useTwoColumns();
// Stack the same two lists on narrow screens so resizing never moves a focused editor between parents.
const sides = computed(() => columns(shown.value).filter((side) => side.length > 0));
// Search leads a wide sheet, the collections a phone's; the DOM order follows, so focus does too.
const rows = computed(() => (wide.value ? (['search', 'collections'] as const) : (['collections', 'search'] as const)));
</script>

<template>
    <TwEmpty
        v-if="trainer.trainer.state === 'none'"
        icon="icon-[lucide--package-open]"
        :title="t('panel-sheet-none')"
        :description="t('panel-sheet-none-body')" />
    <TwEmpty v-else-if="trainer.trainer.state === 'pending'" :title="t('panel-sheet-pending')">
        <template #leading>
            <TwIconTile size="lg"><TwSpinner /></TwIconTile>
        </template>
    </TwEmpty>
    <TwEmpty
        v-else-if="trainer.trainer.state === 'failed'"
        icon="icon-[lucide--cloud-off]"
        :title="t('panel-sheet-failed')"
        :description="trainer.trainer.why" />
    <div v-else-if="ready" class="flex flex-col pb-u-6">
        <div v-if="refused > 0" :class="wide ? 'px-u-6 pb-u-4' : 'px-u-4 pt-u-3'">
            <TwCallout
                tone="warning"
                icon="icon-[lucide--triangle-alert]"
                :title="t('panel-sheet-refused', { count: refused })"
                :description="t('panel-sheet-refused-body')" />
        </div>
        <div class="flex flex-col gap-u-3" :class="wide ? 'pb-u-4' : 'py-u-3'">
            <template v-for="row in rows" :key="row">
                <div v-if="row === 'search'" class="flex items-center gap-u-2" :class="wide ? 'px-u-6' : 'px-u-4'">
                    <TwInput
                        v-model="query"
                        type="search"
                        :placeholder="t('panel-sheet-search')"
                        :aria-label="t('panel-sheet-search')"
                        clear
                        size="lg"
                        class="flex-1">
                        <template #leading><span class="font-bold text-accent-ink" aria-hidden="true">/</span></template>
                        <template #trailing>
                            <span class="type-meta whitespace-nowrap tabular-nums" aria-live="polite">
                                {{ query.trim() ? t('panel-sheet-matches', { count: matches }) : t('panel-section-mods', { count: collection ? matches : mods }) }}
                            </span>
                        </template>
                    </TwInput>
                    <TwButton
                        variant="outline"
                        tone="danger"
                        size="lg"
                        icon="icon-[lucide--rotate-ccw]"
                        :label="t('panel-actions-reset')"
                        :disabled="!online || !live || !values?.can_reset"
                        aria-haspopup="dialog"
                        @click="askReset" />
                </div>
                <CollectionChips
                    v-else-if="collections.length"
                    v-model="chosen"
                    :collections
                    :on="values?.collection ?? null"
                    :class="wide && 'px-u-6!'" />
            </template>
        </div>
        <div v-if="!live" :class="wide ? 'px-u-6 pb-u-4' : 'px-u-4 pb-u-3'">
            <TwCallout icon="icon-[lucide--lock]" :description="t('panel-sheet-start-first')" />
        </div>
        <div v-if="collection" :class="wide && 'px-u-6 pb-u-4'">
            <CollectionStrip :collection :on="values?.collection === collection.id" :live :class="wide && 'rounded-lg'" @activate="activate" />
        </div>
        <TwEmpty v-if="shown.length === 0 && query.trim()" :title="t('panel-sheet-no-match', { query: query.trim() })" />
        <TwEmpty v-else-if="shown.length === 0 && collection" :title="t('panel-collections-empty')" />
        <div :class="two ? 'grid grid-cols-2 items-start gap-u-4 px-u-6' : wide ? 'tw-panel mx-u-6 overflow-hidden rounded-lg' : 'border-t border-panel-stroke'">
            <div
                v-for="(column, index) in sides"
                :key="index"
                :class="two ? 'tw-panel overflow-hidden rounded-lg' : index > 0 && 'border-t border-panel-stroke'">
                <CheatLines
                    :column
                    :drafts
                    :ready
                    :sheet="trainer.sheet"
                    :values="shownValues"
                    :query="query.trim()"
                    :filtered
                    :marks
                    :online
                    :live
                    :folds
                    @stage="stage"
                    @fold="fold" />
            </div>
        </div>
        <ConfirmDialog
            v-model:open="reset"
            :title="t('panel-reset-title')"
            :description="t('panel-reset-body')"
            :confirm="t('panel-actions-reset')"
            @confirm="send({ type: 'reset', sheet: asked })" />
    </div>
</template>
