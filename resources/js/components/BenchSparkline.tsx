export function BenchSparkline({ values }: { values: number[] }) {
    if (values.length === 0) {
        return null;
    }

    const low = Math.min(...values);
    const spread = Math.max(...values) - low;
    const denom = Math.max(values.length - 1, 1);
    const points = values
        .map((value, i) => {
            const x = Number(((i * 83) / denom).toFixed(2));
            const y = Number((spread ? 25 - (19 * (value - low)) / spread : 18).toFixed(2));
            return `${x},${y}`;
        })
        .join(' ');

    return (
        <svg viewBox="0 0 84 32" className="sparkline" aria-hidden="true">
            <polygon points={`0,32 ${points} 83,32`} fill="currentColor" opacity=".075" />
            <polyline
                points={points}
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
                fill="none"
            />
        </svg>
    );
}
