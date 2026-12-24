import { HUES, type Tone } from '@tweak/ui';

import type { Collection } from '@/api';
import type { Ready } from '@/session/state';

/** The desktop's collection glyphs by the key the app sends, as literal classes the icon plugin finds. */
const GLYPHS: Record<string, string> = {
    swords: 'icon-[lucide--swords]',
    shield: 'icon-[lucide--shield]',
    heart: 'icon-[lucide--heart]',
    zap: 'icon-[lucide--zap]',
    skull: 'icon-[lucide--skull]',
    crosshair: 'icon-[lucide--crosshair]',
    flame: 'icon-[lucide--flame]',
    gem: 'icon-[lucide--gem]',
    coins: 'icon-[lucide--coins]',
    rocket: 'icon-[lucide--rocket]',
    ghost: 'icon-[lucide--ghost]',
    crown: 'icon-[lucide--crown]',
};

/** An unknown key shows the first, as on the desktop. */
export const glyphOf = (key: string): string => GLYPHS[key] ?? 'icon-[lucide--swords]';

export const toneOf = (color: number): Tone => HUES[color % HUES.length]!;

/** The row each action is drawn on. */
export const hostsOf = (ready: Ready): Map<number, number> =>
    new Map(ready.cheats.flatMap((row, host) => row.actions.map((action) => [action, host])));

/** The rows of a collection: a member's own, or the one its action is on. */
export const rowsOf = (hosts: Map<number, number>, { mods }: Collection): Set<number> =>
    new Set(mods.map(([cheat]) => hosts.get(cheat) ?? cheat));

/** The `collections` each row is in, in their order; a row in none is left out. */
export function marksOf(
    hosts: Map<number, number>,
    collections: Collection[],
): Map<number, Collection[]> {
    const marks = new Map<number, Collection[]>();
    for (const collection of collections)
        for (const row of rowsOf(hosts, collection)) {
            const of = marks.get(row);
            if (of) of.push(collection);
            else marks.set(row, [collection]);
        }
    return marks;
}
