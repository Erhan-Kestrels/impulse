import { describe, expect, it } from 'vitest';

import { VERSION } from '@/api';

import {
    collectionsOf,
    enginesOf,
    initial,
    isLive,
    isOnline,
    isRunning,
    type Run,
    reduce,
    runOf,
    type State,
    valuesOf,
} from './state';

const run: Run = {
    type: 'run',
    state: 'live',
    game: 0,
    sheet: 2,
    run: 4,
    since: 0,
    why: null,
    conflict: null,
};
const shown: State = {
    ...initial,
    link: 'open',
    trainer: { type: 'trainer', sheet: 2, game: 0, profile: 5, trainer: { state: 'pending' } },
    run,
};
/** The store's fold: each view's patch over the state. */
function apply(state: State, ...views: Parameters<typeof reduce>[0][]): State {
    const kept = { ...state };
    for (const view of views) Object.assign(kept, reduce(view));
    return kept;
}

describe('the session state', () => {
    it('shows values only for the trainer view they name', () => {
        const values = (sheet: number) =>
            apply(shown, {
                type: 'values',
                sheet,
                values: [1],
                reported: [],
                can_reset: false,
                collection: null,
                waits: [true],
                sent: [],
                refused: [],
            });
        expect(valuesOf(values(1))).toBeNull();
        expect(valuesOf(values(2))).toMatchObject({ values: [1], waits: [true] });
    });

    it('lets controls act only on the live game while the socket is open', () => {
        expect(isLive(shown)).toBe(true);
        expect(isLive({ ...shown, link: 'connecting' })).toBe(false);
        expect(isLive({ ...shown, run: { ...run, game: 1 } })).toBe(false);
        expect(isLive({ ...shown, run: { ...run, state: 'starting' } })).toBe(false);
    });

    it('rejects the previous run even for the same game and rows, and keeps the tabs of the game', () => {
        const both = apply(shown, {
            type: 'engines',
            game: 0,
            sheet: 2,
            chosen: 1,
            tabs: [
                { engine: 0, name: 'A', badge: '1', live: true },
                { engine: 1, name: 'B', badge: '1', live: true },
            ],
        });
        expect(enginesOf(both)?.tabs.filter((tab) => tab.live)).toHaveLength(2);
        const next = apply(both, { ...shown.trainer!, sheet: 3 });
        expect(enginesOf(next)?.sheet).toBe(2);
        expect(enginesOf(apply(both, { ...shown.trainer!, game: 1 }))).toBeNull();
        expect(runOf(next)).toBeNull();
        expect(isLive(next)).toBe(false);
        expect(isLive(apply(next, { ...run, sheet: 3, run: 5 }))).toBe(true);
        expect(isLive(apply(next, { ...run, sheet: 3, run: null, state: 'idle' }))).toBe(false);
    });

    it('keeps the collections through a new sheet, not for another trainer', () => {
        const kept = apply(shown, { type: 'collections', sheet: 2, profile: 5, collections: [] });
        expect(collectionsOf(apply(kept, { ...shown.trainer!, sheet: 3 }))?.sheet).toBe(2);
        expect(collectionsOf(apply(kept, { ...shown.trainer!, profile: 6 }))).toBeNull();
    });

    it('is online only on a link whose app speaks this protocol', () => {
        expect(isOnline(apply(shown, { type: 'hello', version: VERSION }))).toBe(true);
        expect(isOnline(apply(shown, { type: 'hello', version: VERSION + 1 }))).toBe(false);
        expect(isOnline({ ...shown, link: 'connecting' })).toBe(false);
    });

    it('takes each note as a new one, so the same words show twice', () => {
        const first = apply(initial, { type: 'note', text: 'a' }).note;
        const again = apply(initial, { type: 'note', text: 'a' }).note;
        expect(first?.text).toBe('a');
        expect(again).not.toBe(first);
    });

    it('names a game running while it starts or is live', () => {
        const game = {
            game: 0,
            name: 'A',
            favorite: false,
            hidden: false,
            open: true,
            live: true,
            blocked: null,
            art: false,
        };
        expect(isRunning(run, game)).toBe(true);
        expect(isRunning({ ...run, state: 'stopping' }, game)).toBe(false);
        expect(isRunning({ ...run, game: 1 }, game)).toBe(false);
    });
});
