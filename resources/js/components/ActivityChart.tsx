import type { DailyPoint } from '@/types/benchmarks';

export function ActivityChart({ series, totalRuns }: { series: DailyPoint[]; totalRuns: number }) {
    const maxRuns = series.reduce((max, day) => Math.max(max, day.runs), 0);
    const ceiling = Math.max(4, Math.ceil(maxRuns / 4) * 4);
    const count = Math.max(series.length - 1, 1);

    const points: Array<[number, number]> = [];
    let path = '';
    series.forEach((day, i) => {
        const x = Number((5 + (i * 490) / count).toFixed(2));
        const y = Number((119 - (day.runs * 114) / ceiling).toFixed(2));
        if (i === 0) {
            path = `M ${x} ${y}`;
        } else {
            const [px, py] = points[i - 1];
            const mid = Number(((px + x) / 2).toFixed(2));
            path += ` C ${mid} ${py} ${mid} ${y} ${x} ${y}`;
        }
        points.push([x, y]);
    });

    const tickStep = Math.max(1, Math.ceil(series.length / 7));
    const avg = series.length > 0 ? totalRuns / series.length : 0;

    return (
        <section className="bench-panel chart-panel">
            <div className="panel-title">
                <div>
                    <h2>Run activity</h2>
                    <p>Benchmark executions over time</p>
                </div>
                <span className="chart-legend">
                    <i /> Runs
                </span>
            </div>
            <div className="chart-wrap">
                <div className="y-axis">
                    {[4, 3, 2, 1, 0].map((tick) => (
                        <span key={tick}>{Math.trunc((ceiling * tick) / 4)}</span>
                    ))}
                </div>
                <div className="plot">
                    <svg
                        viewBox="0 0 500 124"
                        role="img"
                        aria-label="Daily benchmark run counts"
                        preserveAspectRatio="none"
                    >
                        <defs>
                            <linearGradient id="activity-fill" x1="0" y1="0" x2="0" y2="1">
                                <stop stopColor="#ff8650" stopOpacity=".26" />
                                <stop offset="1" stopColor="#ff8650" stopOpacity=".015" />
                            </linearGradient>
                        </defs>
                        {[0, 1, 2, 3, 4].map((row) => (
                            <line
                                key={row}
                                x1="0"
                                x2="500"
                                y1={5 + row * 28.5}
                                y2={5 + row * 28.5}
                                stroke="var(--line)"
                                strokeDasharray="3 4"
                                vectorEffect="non-scaling-stroke"
                            />
                        ))}
                        {path && <path d={`${path} L 495 119 L 5 119 Z`} fill="url(#activity-fill)" />}
                        {path && (
                            <path
                                d={path}
                                fill="none"
                                stroke="#f27b42"
                                strokeWidth="2.8"
                                vectorEffect="non-scaling-stroke"
                            />
                        )}
                        {points.map(([x, y], i) => (
                            <circle
                                key={series[i].label + i}
                                cx={x}
                                cy={y}
                                r="3"
                                stroke="#ec783e"
                                strokeWidth="1.7"
                                fill="var(--surface)"
                                vectorEffect="non-scaling-stroke"
                            >
                                <title>
                                    {series[i].label} · {series[i].runs} runs
                                </title>
                            </circle>
                        ))}
                    </svg>
                    <div className="x-axis">
                        {series.map((day, i) =>
                            i === series.length - 1 || (i % tickStep === 0 && i < series.length - 2) ? (
                                <span key={day.label + i}>{day.label}</span>
                            ) : null,
                        )}
                    </div>
                </div>
            </div>
            <div className="chart-summary">
                <span>
                    <i />
                    Daily average
                </span>
                <strong>
                    {avg.toFixed(1)} <small>runs</small>
                </strong>
            </div>
        </section>
    );
}
