import { BenchModelIcon, Icon } from '@/components/Icons';
import type { RankingEntry, SectionKey, SortColumn } from '@/types/benchmarks';

interface Props {
    current: SectionKey;
    ranking: RankingEntry[];
    sortBy: SortColumn;
    sortDir: 'asc' | 'desc';
    onNavigate: (section: SectionKey) => void;
    onSort: (column: SortColumn) => void;
}

export function LeaderboardPanel({ current, ranking, sortBy, sortDir, onNavigate, onSort }: Props) {
    const visibleEntries = current === 'overview' ? ranking.slice(0, 5) : ranking;
    const columns: Array<{ key: SortColumn; label: string }> = [
        { key: 'model', label: 'Model' },
        ...(current === 'leaderboard'
            ? ([
                  { key: 'runs', label: 'Runs' },
                  { key: 'latency', label: 'Avg. latency' },
                  { key: 'cost', label: 'Cost' },
              ] as const)
            : []),
        { key: 'accuracy', label: 'Pass rate' },
    ];

    return (
        <section className="bench-panel rank-panel">
            <div className="panel-title">
                <div>
                    <h2>Model leaderboard</h2>
                    <p>Ranked by test pass rate</p>
                </div>
                {current === 'overview' && (
                    <button type="button" className="panel-link" onClick={() => onNavigate('leaderboard')}>
                        View all <Icon name="arrow-up-right" />
                    </button>
                )}
            </div>

            {ranking.length === 0 ? (
                <div className="empty-state">
                    <Icon name="trophy" />
                    <h3>No ranked models yet</h3>
                    <p>Complete a model evaluation to enter the leaderboard. Reference runs are excluded.</p>
                </div>
            ) : (
                <div className="table-scroll">
                    <table className="bench-table rank-table">
                        <thead>
                            <tr>
                                <th>Rank</th>
                                {columns.map(({ key, label }) => (
                                    <th key={key} className={key === 'accuracy' ? 'align-right' : undefined}>
                                        <button
                                            type="button"
                                            className="sort-header"
                                            aria-label={`Sort by ${label}`}
                                            onClick={() => onSort(key)}
                                        >
                                            {label}
                                            <Icon
                                                name={
                                                    sortBy === key
                                                        ? sortDir === 'asc'
                                                            ? 'arrow-up'
                                                            : 'arrow-down'
                                                        : 'chevrons-up-down'
                                                }
                                            />
                                        </button>
                                    </th>
                                ))}
                            </tr>
                        </thead>
                        <tbody>
                            {visibleEntries.map((entry, idx) => (
                                <tr key={`${entry.model_key}-${entry.model_id}`}>
                                    <td>
                                        <span className={`rank-number ${idx === 0 ? 'rank-first' : ''}`}>
                                            {String(idx + 1).padStart(2, '0')}
                                        </span>
                                    </td>
                                    <td>
                                        <div className="model-cell">
                                            <BenchModelIcon model={entry.model_key} />
                                            <div>
                                                <strong>{entry.model_name}</strong>
                                                <small>{entry.family}</small>
                                            </div>
                                        </div>
                                    </td>
                                    {current === 'leaderboard' && (
                                        <>
                                            <td>{entry.runs}</td>
                                            <td>{(entry.latency / 1000).toFixed(2)} s</td>
                                            <td>{entry.priced ? `$${entry.cost.toFixed(4)}` : '—'}</td>
                                        </>
                                    )}
                                    <td className="align-right">
                                        <span className="rate">{entry.accuracy.toFixed(1)}%</span>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
        </section>
    );
}
