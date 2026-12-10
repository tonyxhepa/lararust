import { Link } from '@inertiajs/react';
import { BenchModelIcon, Icon } from '@/components/Icons';
import type { RunsPage, SectionKey, TaskSummary } from '@/types/benchmarks';

interface Props {
    current: SectionKey;
    runs: RunsPage;
    tasksByKey: Record<string, TaskSummary>;
    search: string;
    onSearchChange: (value: string) => void;
    onNavigate: (section: SectionKey) => void;
    onInspect: (id: number) => void;
}

export function RunsPanel({ current, runs, tasksByKey, search, onSearchChange, onNavigate, onInspect }: Props) {
    return (
        <section className="bench-panel">
            <div className="panel-title">
                <div>
                    <h2>{current === 'overview' ? 'Recent runs' : 'Run history'}</h2>
                    <p>Inspect individual evaluations and test results</p>
                </div>
                {current === 'overview' ? (
                    <button type="button" className="panel-link" onClick={() => onNavigate('runs')}>
                        View all <Icon name="arrow-up-right" />
                    </button>
                ) : (
                    <label className="bench-search">
                        <Icon name="magnifying-glass" />
                        <input
                            aria-label="Filter runs by model"
                            value={search}
                            onChange={(event) => onSearchChange(event.target.value)}
                            placeholder="Filter by model"
                        />
                    </label>
                )}
            </div>

            {runs.data.length > 0 ? (
                <>
                    <div className="table-scroll">
                        <table className="bench-table runs-table">
                            <thead>
                                <tr>
                                    <th>Run</th>
                                    <th>Model</th>
                                    <th>Task</th>
                                    <th>Status</th>
                                    <th>Tests</th>
                                    <th>Created</th>
                                    <th />
                                </tr>
                            </thead>
                            <tbody>
                                {runs.data.map((run) => (
                                    <tr key={run.id}>
                                        <td>
                                            <button
                                                type="button"
                                                className="run-link"
                                                onClick={() => onInspect(run.id)}
                                            >
                                                #{String(run.id).padStart(4, '0')}
                                            </button>
                                        </td>
                                        <td>
                                            <div className="model-cell">
                                                <BenchModelIcon model={run.model_key} />
                                                <strong>{run.model_name}</strong>
                                            </div>
                                        </td>
                                        <td>{tasksByKey[run.task]?.name ?? run.task}</td>
                                        <td>
                                            <span className={`status status-${run.status}`}>
                                                {run.status.charAt(0).toUpperCase() + run.status.slice(1)}
                                            </span>
                                        </td>
                                        <td className="mono">{run.checks > 0 ? `${run.passed}/${run.checks}` : '—'}</td>
                                        <td>{run.created_at_display}</td>
                                        <td>
                                            <button
                                                type="button"
                                                className="icon-button"
                                                aria-label={`Inspect run ${run.id}`}
                                                onClick={() => onInspect(run.id)}
                                            >
                                                <Icon name="chevron-right" />
                                            </button>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>

                    {current === 'runs' && runs.last_page > 1 && (
                        <div className="pagination-wrap">
                            <nav className="pagination-nav" aria-label="Pagination">
                                <span>
                                    Page {runs.current_page} of {runs.last_page} · {runs.total} runs
                                </span>
                                <div className="pagination-links">
                                    {runs.links.map((link, index) =>
                                        link.url ? (
                                            <Link
                                                key={`${link.label}-${index}`}
                                                href={link.url}
                                                preserveScroll
                                                className={`pagination-link ${link.active ? 'active' : ''}`}
                                                dangerouslySetInnerHTML={{ __html: link.label }}
                                            />
                                        ) : (
                                            <span
                                                key={`${link.label}-${index}`}
                                                className="pagination-link disabled"
                                                dangerouslySetInnerHTML={{ __html: link.label }}
                                            />
                                        ),
                                    )}
                                </div>
                            </nav>
                        </div>
                    )}
                </>
            ) : (
                <div className="empty-state">
                    <Icon name="command-line" />
                    <h3>No runs in this view</h3>
                    <p>Choose another filter or start a benchmark.</p>
                </div>
            )}
        </section>
    );
}
