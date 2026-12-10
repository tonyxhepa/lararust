import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/Icons';

type Appearance = 'light' | 'dark' | 'system';

function applyAppearance(pref: Appearance) {
    const dark = pref === 'dark' || (pref === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.classList.toggle('dark', dark);
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) {
        meta.setAttribute('content', dark ? '#15171b' : '#f7f8fa');
    }
}

export function AppearanceMenu() {
    const [open, setOpen] = useState(false);
    const [pref, setPref] = useState<Appearance>('system');
    const containerRef = useRef<HTMLDivElement>(null);

    useEffect(() => {
        try {
            const saved = localStorage.getItem('bench_appearance');
            if (saved === 'light' || saved === 'dark' || saved === 'system') {
                setPref(saved);
                applyAppearance(saved);
            }
        } catch {
            // ignore storage restrictions
        }
    }, []);

    useEffect(() => {
        const media = window.matchMedia('(prefers-color-scheme: dark)');
        const onChange = () => {
            if (pref === 'system') {
                applyAppearance('system');
            }
        };
        media.addEventListener('change', onChange);
        return () => media.removeEventListener('change', onChange);
    }, [pref]);

    useEffect(() => {
        if (!open) return;
        const onClick = (event: MouseEvent) => {
            if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
                setOpen(false);
            }
        };
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') setOpen(false);
        };
        document.addEventListener('mousedown', onClick);
        document.addEventListener('keydown', onKeyDown);
        return () => {
            document.removeEventListener('mousedown', onClick);
            document.removeEventListener('keydown', onKeyDown);
        };
    }, [open]);

    const choose = (next: Appearance) => {
        setPref(next);
        try {
            localStorage.setItem('bench_appearance', next);
        } catch {
            // ignore storage restrictions
        }
        applyAppearance(next);
        setOpen(false);
    };

    return (
        <div className="appearance-control" ref={containerRef}>
            <button
                type="button"
                className="icon-button"
                aria-label="Appearance"
                title="Appearance"
                aria-expanded={open}
                onClick={() => setOpen((prev) => !prev)}
            >
                <Icon name="sun" className="dark:hidden" />
                <Icon name="moon" className="hidden dark:block" />
            </button>
            {open && (
                <div className="source-menu" role="menu" aria-label="Appearance">
                    {(
                        [
                            ['light', 'Light', 'sun'],
                            ['dark', 'Dark', 'moon'],
                            ['system', 'System', 'computer-desktop'],
                        ] as const
                    ).map(([value, label, icon]) => (
                        <button
                            key={value}
                            type="button"
                            role="menuitemradio"
                            aria-checked={pref === value}
                            className={pref === value ? 'active' : undefined}
                            onClick={() => choose(value)}
                        >
                            <Icon name={icon} />
                            <span>{label}</span>
                        </button>
                    ))}
                </div>
            )}
        </div>
    );
}
