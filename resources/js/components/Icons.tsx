import type { SVGProps } from 'react';

type IconProps = SVGProps<SVGSVGElement>;

export function Icon({ name, className, ...props }: { name: string } & IconProps) {
    const shared: SVGProps<SVGSVGElement> = {
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        strokeWidth: 1.7,
        strokeLinecap: 'round',
        strokeLinejoin: 'round',
        'aria-hidden': true,
        className,
        ...props,
    };

    switch (name) {
        case 'squares-2x2':
            return (
                <svg {...shared}>
                    <rect x="3.5" y="3.5" width="7" height="7" rx="1.5" />
                    <rect x="13.5" y="3.5" width="7" height="7" rx="1.5" />
                    <rect x="3.5" y="13.5" width="7" height="7" rx="1.5" />
                    <rect x="13.5" y="13.5" width="7" height="7" rx="1.5" />
                </svg>
            );
        case 'command-line':
            return (
                <svg {...shared}>
                    <rect x="3" y="4.5" width="18" height="15" rx="2.5" />
                    <path d="m7.5 9.5 3 2.5-3 2.5" />
                    <path d="M12.5 14.5h4" />
                </svg>
            );
        case 'trophy':
            return (
                <svg {...shared}>
                    <path d="M8 21h8M12 17v4M7 4h10v5a5 5 0 0 1-10 0V4Z" />
                    <path d="M7 6H4.5a1.5 1.5 0 0 0-1.5 1.5v1A3.5 3.5 0 0 0 6.5 12H7M17 6h2.5A1.5 1.5 0 0 1 21 7.5v1a3.5 3.5 0 0 1-3.5 3.5H17" />
                </svg>
            );
        case 'rectangle-stack':
            return (
                <svg {...shared}>
                    <rect x="3.5" y="10.5" width="17" height="9" rx="2" />
                    <path d="M5.5 7.5h13M7.5 4.5h9" />
                </svg>
            );
        case 'cpu-chip':
            return (
                <svg {...shared}>
                    <rect x="6" y="6" width="12" height="12" rx="2" />
                    <rect x="9.5" y="9.5" width="5" height="5" rx="0.5" />
                    <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
                </svg>
            );
        case 'code-bracket':
            return (
                <svg {...shared}>
                    <path d="m17.25 6.75 4.5 5.25-4.5 5.25m-10.5 0L2.25 12l4.5-5.25m7.5-3-4.5 16.5" />
                </svg>
            );
        case 'cloud':
            return (
                <svg {...shared}>
                    <path d="M6.5 18.5h11a4 4 0 0 0 .8-7.92A5.5 5.5 0 0 0 7.6 8.35 4.25 4.25 0 0 0 6.5 18.5Z" />
                </svg>
            );
        case 'square-3-stack-3d':
            return (
                <svg {...shared}>
                    <path d="m12 3 9 4.5-9 4.5-9-4.5L12 3Z" />
                    <path d="m3 12 9 4.5 9-4.5" />
                    <path d="m3 16.5 9 4.5 9-4.5" />
                </svg>
            );
        case 'bars-3':
            return (
                <svg {...shared}>
                    <path d="M4 6.5h16M4 12h16M4 17.5h16" />
                </svg>
            );
        case 'chevron-down':
            return (
                <svg {...shared}>
                    <path d="m6 9 6 6 6-6" />
                </svg>
            );
        case 'chevron-right':
            return (
                <svg {...shared}>
                    <path d="m9 6 6 6-6 6" />
                </svg>
            );
        case 'user-circle':
            return (
                <svg {...shared}>
                    <circle cx="12" cy="12" r="9" />
                    <circle cx="12" cy="9.5" r="2.75" />
                    <path d="M6.8 18.5a6.2 6.2 0 0 1 10.4 0" />
                </svg>
            );
        case 'beaker':
            return (
                <svg {...shared}>
                    <path d="M9 3h6M10 3v5.2L5.2 16.5A2.5 2.5 0 0 0 7.35 20h9.3a2.5 2.5 0 0 0 2.15-3.5L14 8.2V3" />
                    <path d="M7.5 14h9" />
                </svg>
            );
        case 'sun':
            return (
                <svg {...shared}>
                    <circle cx="12" cy="12" r="4" />
                    <path d="M12 2.5v2M12 19.5v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2.5 12h2M19.5 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
                </svg>
            );
        case 'moon':
            return (
                <svg {...shared}>
                    <path d="M20.5 14.5A8.5 8.5 0 1 1 9.5 3.5a6.7 6.7 0 0 0 11 11Z" />
                </svg>
            );
        case 'computer-desktop':
            return (
                <svg {...shared}>
                    <rect x="3" y="4" width="18" height="12" rx="2" />
                    <path d="M8 20h8M12 16v4" />
                </svg>
            );
        case 'plus':
            return (
                <svg {...shared}>
                    <path d="M12 5v14M5 12h14" />
                </svg>
            );
        case 'arrow-up-right':
            return (
                <svg {...shared}>
                    <path d="M7 17 17 7M8 7h9v9" />
                </svg>
            );
        case 'arrow-right':
            return (
                <svg {...shared}>
                    <path d="M5 12h14m-5-5 5 5-5 5" />
                </svg>
            );
        case 'arrow-up':
            return (
                <svg {...shared}>
                    <path d="M12 19V5m-5 5 5-5 5 5" />
                </svg>
            );
        case 'arrow-down':
            return (
                <svg {...shared}>
                    <path d="M12 5v14m-5-5 5 5 5-5" />
                </svg>
            );
        case 'chevrons-up-down':
            return (
                <svg {...shared}>
                    <path d="m8 9 4-4 4 4M8 15l4 4 4-4" />
                </svg>
            );
        case 'calendar-days':
            return (
                <svg {...shared}>
                    <rect x="3.5" y="5" width="17" height="15.5" rx="2" />
                    <path d="M8 3v4M16 3v4M3.5 9.5h17" />
                </svg>
            );
        case 'check-badge':
            return (
                <svg {...shared}>
                    <path d="M9 12.75 11.25 15 15 9.75" />
                    <circle cx="12" cy="12" r="9" />
                </svg>
            );
        case 'bolt':
            return (
                <svg {...shared}>
                    <path d="M13 2.5 4.5 13.5h6.5L10 21.5l9.5-11H13l0-8Z" />
                </svg>
            );
        case 'wallet':
            return (
                <svg {...shared}>
                    <rect x="3" y="6" width="18" height="13" rx="2.5" />
                    <path d="M3 10h18M15 14h2" />
                </svg>
            );
        case 'magnifying-glass':
            return (
                <svg {...shared}>
                    <circle cx="11" cy="11" r="6.5" />
                    <path d="m16 16 4.5 4.5" />
                </svg>
            );
        case 'play':
            return (
                <svg {...shared} fill="currentColor" stroke="none">
                    <path d="M6.5 5.2c0-.9 1-1.45 1.75-.98l10.2 6.8a1.15 1.15 0 0 1 0 1.96l-10.2 6.8A1.15 1.15 0 0 1 6.5 18.8V5.2Z" />
                </svg>
            );
        case 'check-circle':
            return (
                <svg {...shared}>
                    <circle cx="12" cy="12" r="9" />
                    <path d="m8.75 12.25 2.25 2.25 4.25-4.75" />
                </svg>
            );
        case 'x-circle':
            return (
                <svg {...shared}>
                    <circle cx="12" cy="12" r="9" />
                    <path d="m9.5 9.5 5 5m0-5-5 5" />
                </svg>
            );
        case 'x-mark':
            return (
                <svg {...shared}>
                    <path d="M6 6l12 12M18 6 6 18" />
                </svg>
            );
        default:
            return (
                <svg {...shared}>
                    <circle cx="12" cy="12" r="8" />
                </svg>
            );
    }
}

export function BenchModelIcon({ model }: { model: string }) {
    const rays = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    const loops = [0, 1, 2, 3, 4, 5];

    return (
        <span className={`model-mark mark-${model}`} aria-hidden="true">
            {model === 'claude' ? (
                <svg viewBox="0 0 28 28" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round">
                    {rays.map((ray) => (
                        <path key={ray} d="M14 13.8 13 3.8" transform={`rotate(${ray * 27.7} 14 14)`} />
                    ))}
                </svg>
            ) : model === 'gpt' ? (
                <svg viewBox="0 0 28 28" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round">
                    {loops.map((loop) => (
                        <path
                            key={loop}
                            d="M14 5.5c3.6-3.5 9.3.6 7.5 4.8l-1.4 2.8-6-3.5-5 2.8"
                            transform={`rotate(${loop * 60} 14 14)`}
                        />
                    ))}
                </svg>
            ) : model === 'gemini' ? (
                <svg viewBox="0 0 28 28">
                    <path
                        d="M14 1.5C15.3 8.7 19.8 12.8 26 14c-6.8 1.4-10.9 5.6-12 12.5C12.4 19.4 8.1 15.3 2 14c6.7-1.4 10.8-5.9 12-12.5Z"
                        fill="currentColor"
                    />
                </svg>
            ) : model === 'deepseek' ? (
                <svg viewBox="0 0 28 28" fill="currentColor">
                    <path d="M2 10c3.7-2 5.7-.8 8.3 1.4 2.8 2.4 6.1 3 10 1.7l-1.8-3.5c2.8 1.1 5.1.4 7.2-1.6.2 4.8-1.6 7.7-5 9.2-2.7 5.3-10 5.7-14.2 1.8-2.3-2-4-5.4-4.5-9Z" />
                </svg>
            ) : model === 'mtplx' || model === 'omlx' || model === 'ollama' ? (
                <Icon name="cpu-chip" />
            ) : (
                <Icon name="code-bracket" />
            )}
        </span>
    );
}
