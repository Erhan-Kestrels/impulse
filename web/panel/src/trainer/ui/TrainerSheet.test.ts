import { mount } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { nextTick } from 'vue';

import type { CheatRow, Line } from '@/api';
import type { Collections, Trainer, Values } from '@/session/state';
import { send } from '@/session/store';

import TrainerSheet from './TrainerSheet.vue';

vi.mock('@/session/store', async (original) => ({
    ...(await original<typeof import('@/session/store')>()),
    send: vi.fn(),
}));

it('retains an offscreen draft only for the same sheet and original value', async () => {
    const host = document.createElement('main');
    host.style.overflowY = 'auto';
    Object.defineProperty(host, 'clientHeight', { value: 400 });
    document.body.append(host);
    const cheats = Array.from(
        { length: 200 },
        (_, i): CheatRow => ({
            name: `Field ${i}`,
            description: null,
            instructions: null,
            keys: [],
            label: null,
            actions: [],
            parent: null,
            depth: 0,
            pinned: false,
            pinnable: true,
            control:
                i === 3
                    ? {
                          kind: 'number',
                          apply: true,
                          add: false,
                          once: false,
                          min: 0,
                          max: 100,
                          step: 1,
                      }
                    : { kind: 'toggle' },
        }),
    );
    const lines = cheats.map((_, cheat): Line => ({ line: 'row', cheat, level: 0 }));
    const trainer: Trainer = {
        type: 'trainer',
        game: 1,
        profile: 0,
        sheet: 42,
        trainer: {
            state: 'ready',
            cheats,
            sections: [{ name: 'Group', key: 'group', pinned: false, lines }],
        },
    };
    const values: Values = {
        type: 'values',
        sheet: 42,
        values: cheats.map(() => 0),
        reported: [],
        can_reset: false,
        collection: null,
        waits: [],
        sent: [],
        refused: [],
    };
    const view = mount(TrainerSheet, {
        attachTo: host,
        props: { trainer, collections: null, values, live: true, online: true },
    });
    const jump = async (index: number) => {
        host.scrollTop = index * 64;
        host.dispatchEvent(new Event('scroll'));
        await nextTick();
    };
    const input = '[data-row="4"] input:not([type="hidden"])';
    const stage = async () => {
        await view.get(input).trigger('keydown', { key: 'ArrowUp' });
        (view.get(input).element as HTMLInputElement).blur();
        await jump(100);
        expect(view.find(input).exists()).toBe(false);
    };
    await nextTick();
    await stage();
    await view.setProps({ values: { ...values, values: [0, 0, 1, 0] } });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('1');
    await jump(100);
    await view.setProps({ values: { ...values, values: [0, 0, 1, 7] } });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('7');
    await stage();
    await view.setProps({ trainer: { ...trainer, sheet: 43 }, values: { ...values, sheet: 43 } });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('0');
    expect(send).not.toHaveBeenCalled();
    await view.get(input).trigger('keydown', { key: 'ArrowUp' });
    await view
        .findAll('button')
        .find((button) => button.text() === 'Apply')!
        .trigger('click');
    expect(send).toHaveBeenCalledExactlyOnceWith({ type: 'set', sheet: 43, cheat: 3, value: 1 });
    await view.setProps({ values: { ...values, sheet: 43, values: [0, 0, 0, 1] } });
    await view
        .findAll('button')
        .find((button) => button.text() === 'Apply')!
        .trigger('click');
    expect(send).toHaveBeenCalledTimes(2);
    cheats[3]!.control = {
        kind: 'number',
        once: true,
        apply: false,
        add: false,
        min: 0,
        max: 100,
        step: 1,
    };
    await view.setProps({ trainer: { ...trainer, sheet: 44 }, values: { ...values, sheet: 44 } });
    await view.get(input).setValue('30');
    await view.get(input).trigger('change');
    await view.get(input).trigger('blur');
    expect((view.get(input).element as HTMLInputElement).value).toBe('30');
    await jump(100);
    await view.setProps({ live: false });
    await view.setProps({ live: true });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('');
    view.unmount();
    host.remove();
});

it('shows the game beside a number, a readout by option, and sends nothing for reports', async () => {
    const row = (
        name: string,
        control: CheatRow['control'],
        more: Partial<CheatRow> = {},
    ): CheatRow => ({
        name,
        description: null,
        instructions: null,
        keys: [],
        label: null,
        actions: [],
        parent: null,
        depth: 0,
        pinned: false,
        pinnable: true,
        control,
        ...more,
    });
    const cheats = [
        row('Gold', {
            kind: 'number',
            apply: true,
            add: true,
            once: false,
            min: 0,
            max: 99,
            step: 1,
        }),
        row('Weather', { kind: 'readout', options: ['Clear', 'Rain'] }),
        row('Speed', {
            kind: 'selection',
            options: ['Slow', 'Fast'],
            presets: [0.5, 2],
            apply: false,
            add: false,
        }),
        row('Wall', { kind: 'toggle' }, { instructions: 'Open the door first.' }),
    ];
    const trainer: Trainer = {
        type: 'trainer',
        game: 1,
        profile: 0,
        sheet: 7,
        trainer: {
            state: 'ready',
            cheats,
            sections: [
                {
                    name: 'All',
                    key: 'all',
                    pinned: false,
                    lines: cheats.map((_, cheat): Line => ({ line: 'row', cheat, level: 0 })),
                },
            ],
        },
    };
    const values: Values = {
        type: 'values',
        sheet: 7,
        values: [0, 0, 0, 0],
        reported: [
            [0, 40],
            [1, 1],
            [2, 2],
            [3, 1],
        ],
        can_reset: false,
        collection: null,
        waits: [false, false, false, false],
        sent: [],
        refused: [[3, 'moved']],
    };
    vi.mocked(send).mockClear();
    const view = mount(TrainerSheet, {
        props: { trainer, collections: null, values, live: true, online: true },
    });
    await nextTick();
    expect(view.text()).toContain('Game 40');
    expect(view.get('[data-row="2"]').text()).toContain('Weather');
    expect(view.get('[data-row="2"]').text()).toContain('Rain');
    expect(view.get('[data-row="3"]').text()).toContain('Fast');
    expect(view.get('[data-row="4"] [role="switch"]').attributes('aria-checked')).toBe('true');
    expect(view.get('[data-row="4"] [data-tone="danger"]').text()).toContain(
        'Open the door first.',
    );
    const reset = view.findAll('button').find((button) => button.text() === 'Reset')!;
    expect(reset.attributes('disabled')).toBeDefined();
    await view.setProps({
        values: {
            ...values,
            values: [0, 0, 0, 1],
            reported: [[3, 0]],
            can_reset: true,
        },
    });
    expect(view.get('[data-row="4"] [role="switch"]').attributes('aria-checked')).toBe('false');
    expect(reset.attributes('disabled')).toBeUndefined();
    expect(send).not.toHaveBeenCalled();
    view.unmount();
});

it('filters by a collection, turns it on by id and stays on it through a new sheet', async () => {
    const row = (name: string, more: Partial<CheatRow> = {}): CheatRow => ({
        name,
        description: null,
        instructions: null,
        keys: [],
        label: null,
        actions: [],
        parent: null,
        depth: 0,
        pinned: false,
        pinnable: true,
        control: { kind: 'toggle' },
        ...more,
    });
    // Freeze is an action on Gold's row.
    const cheats = [
        row('Armor'),
        row('Speed'),
        row('Gold', { actions: [3] }),
        row('Gold freeze', { label: 'Freeze' }),
    ];
    const lines = [0, 1, 2].map((cheat): Line => ({ line: 'row', cheat, level: 0 }));
    const sections = [{ name: 'All', key: 'all', pinned: false, lines }];
    const trainer: Trainer = {
        type: 'trainer',
        game: 1,
        profile: 0,
        sheet: 7,
        trainer: { state: 'ready', cheats, sections },
    };
    const mark = { icon: 'gem', color: 0 };
    const collections: Collections = {
        type: 'collections',
        sheet: 7,
        profile: 0,
        collections: [
            {
                ...mark,
                id: 4,
                name: 'Boss',
                mods: [
                    [0, 1],
                    [3, 1],
                ],
            },
            { ...mark, id: 9, name: 'Farm', mods: [[2, null]] },
        ],
    };
    const values: Values = {
        type: 'values',
        sheet: 7,
        values: [0, 0, 0, 0],
        reported: [],
        can_reset: false,
        collection: null,
        waits: [false, false, false, false],
        sent: [],
        refused: [],
    };
    vi.mocked(send).mockClear();
    const view = mount(TrainerSheet, {
        props: { trainer, collections, values, live: false, online: true },
    });
    const button = (name: string) => view.findAll('button').find((one) => one.text() === name)!;
    const marks = () => view.findAll('[role="img"]').map((one) => one.attributes('title'));
    const names = () => ['Armor', 'Speed', 'Gold'].filter((name) => view.text().includes(name));
    await nextTick();
    expect(marks()).toEqual(['Boss', 'Boss, Farm']);

    await button('Boss').trigger('click');
    expect(names()).toEqual(['Armor', 'Gold']);
    expect(marks()).toEqual(['Farm']);
    // At rest: what it would set.
    expect(view.get('[role="switch"]').attributes('aria-checked')).toBe('true');
    expect(button('Activate').attributes('disabled')).toBeDefined();
    expect(send).not.toHaveBeenCalled();

    await view.setProps({ live: true, trainer: { ...trainer, sheet: 8 } });
    await view.setProps({
        collections: { ...collections, sheet: 8 },
        values: { ...values, sheet: 8 },
    });
    expect(names()).toEqual(['Armor', 'Gold']);
    expect(view.get('[role="switch"]').attributes('aria-checked')).toBe('false');
    await button('Activate').trigger('click');
    expect(send).toHaveBeenLastCalledWith({ type: 'activate', sheet: 8, collection: 4, on: true });
    await view.setProps({ values: { ...values, sheet: 8, collection: 4 } });
    await button('Turn off').trigger('click');
    expect(send).toHaveBeenLastCalledWith({ type: 'activate', sheet: 8, collection: 4, on: false });

    await button('Farm').trigger('click');
    expect(names()).toEqual(['Gold']);
    expect(button('Activate').attributes('disabled')).toBeDefined();
    // Deleted on the PC: the whole list is back.
    const left = collections.collections.slice(0, 1);
    await view.setProps({ collections: { ...collections, sheet: 8, collections: left } });
    expect(names()).toEqual(['Armor', 'Speed', 'Gold']);
    view.unmount();
});
