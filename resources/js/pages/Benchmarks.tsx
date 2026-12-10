import { Head, Link, router, usePage, usePoll } from '@inertiajs/react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ActivityChart } from '@/components/ActivityChart';
import { AppearanceMenu } from '@/components/AppearanceMenu';
import { LaunchBenchmarkModal, RunDetailModal } from '@/components/BenchDialogs';
import { BenchSparkline } from '@/components/BenchSparkline';
import { Icon } from '@/components/Icons';
import { LeaderboardPanel } from '@/components/LeaderboardPanel';
import { RunsPanel } from '@/components/RunsPanel';
import type { BenchmarksPageProps, SectionKey, SharedProps, SortColumn, TaskSummary } from '@/types/benchmarks';

const NAV_GROUPS: Array<{ group: string; items: Array<[SectionKey, string, string]> }> = [
    {
        group: 'Workspace',
        items: [
            ['overview', 'Overview', 'squares-2x2'],
            ['runs', 'Benchmark runs', 'command-line'],
            ['leaderboard', 'Leaderboard', 'trophy'],
        ],
    },
    {
        group: 'Library',
        items: [
            ['tasks', 'Task library', 'rectangle-stack'],
            ['providers', 'Model providers', 'cpu-chip'],
        ],
    },
];

function formatNumber(n: number): string {
    return new Intl.NumberFormat('en-US').format(n);
}

export default function Benchmarks(props: BenchmarksPageProps) {
    const { auth } = usePage<SharedProps>().props;
    const [menuOpen, setMenuOpen] = useState(false);
    const [sourceOpen, setSourceOpen] = useState(false);
    const [launchOpen, setLaunchOpen] = useState(false);
    const [launchTask, setLaunchTask] = useState('revenue');
    const [searchInput, setSearchInput] = useState(props.search);
    const sourceRef = useRef<HTMLDivElement>(null);

    useEffect(() => {
        setSearchInput(props.search);
    }, [props.search]);

    const tasksByKey = useMemo(() => {
        const map: Record<string, TaskSummary> = {};
        for (const task of props.tasks) {
            map[task.key] = task;
        }
        return map;
    }, [props.tasks]);

    const shouldFastPoll = props.pending;
    const shouldSlowPoll =
        !props.pending &&
        !props.sample &&
        (props.current === 'overview' || props.current === 'leaderboard' || props.current === 'runs');

    const fastPoll = usePoll(3000, {}, { autoStart: false });
    const slowPoll = usePoll(15000, {}, { autoStart: false });

    useEffect(() => {
        if (shouldFastPoll) {
            fastPoll.start();
            slowPoll.stop();
        } else if (shouldSlowPoll) {
            fastPoll.stop();
            slowPoll.start();
        } else {
            fastPoll.stop();
            slowPoll.stop();
        }
    }, [shouldFastPoll, shouldSlowPoll, fastPoll, slowPoll]);

    useEffect(() => {
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setMenuOpen(false);
                setSourceOpen(false);
            }
        };
        const onClick = (event: MouseEvent) => {
            if (sourceRef.current && !sourceRef.current.contains(event.target as Node)) {
                setSourceOpen(false);
            }
        };
        document.addEventListener('keydown', onKeyDown);
        document.addEventListener('mousedown', onClick);
        return () => {
            document.removeEventListener('keydown', onKeyDown);
            document.removeEventListener('mousedown', onClick);
        };
    }, []);

    const visit = useCallback(
        (overrides: Record<string, string | number | undefined>) => {
            const params: Record<string, string | number> = {
                view: props.current,
                workspace: props.source,
                days: props.days,
                sort: props.sortBy,
                dir: props.sortDir,
            };
            if (props.taskFilter) params.task = props.taskFilter;
            if (props.search) params.search = props.search;
            if (props.detail) params.detail = props.detail.id;

            for (const [key, value] of Object.entries(overrides)) {
                if (value === undefined || value === '') {
                    delete params[key];
                } else {
                    params[key] = value;
                }
            }

            router.get('/', params, {
                preserveState: true,
                preserveScroll: true,
            });
        },
        [
            props.current,
            props.source,
            props.days,
            props.sortBy,
            props.sortDir,
            props.taskFilter,
            props.search,
            props.detail,
        ],
    );

    const navigate = (section: SectionKey) => {
        setMenuOpen(false);
        setSearchInput('');
        visit({ view: section, search: undefined, task: undefined, detail: undefined });
    };

    const sortLeaderboard = (column: SortColumn) => {
        const nextDir = props.sortBy === column && props.sortDir === 'asc' ? 'desc' : 'asc';
        visit({ sort: column, dir: nextDir });
    };

    const openLaunch = (taskKey?: string) => {
        if (taskKey && tasksByKey[taskKey]) {
            setLaunchTask(taskKey);
        }
        setLaunchOpen(true);
    };

    const inspectRun = (id: number) => {
        visit({ detail: id });
    };

    const closeDetail = () => {
        visit({ detail: undefined });
    };

    useEffect(() => {
        if (searchInput === props.search) return;
        const timer = window.setTimeout(() => {
            visit({ search: searchInput || undefined });
        }, 300);
        return () => window.clearTimeout(timer);
    }, [searchInput, props.search, visit]);

    const { totals, series } = props;
    const metrics = [
        {
            label: 'Total runs',
            value: formatNumber(totals.runs),
            note: `${totals.models} models evaluated`,
            icon: 'command-line',
            key: 'runs' as const,
            values: series.map((d) => d.runs),
        },
        {
            label: 'Test pass rate',
            value: totals.checks > 0 ? `${((100 * totals.passed) / totals.checks).toFixed(1)}%` : '—',
            note: `${formatNumber(totals.passed)} passed checks`,
            icon: 'check-badge',
            key: 'accuracy' as const,
            values: series.map((d) => d.accuracy),
        },
        {
            label: 'Avg. latency',
            value: totals.latency !== null ? `${(totals.latency / 1000).toFixed(2)}s` : '—',
            note: 'Per completed run',
            icon: 'bolt',
            key: 'latency' as const,
            values: series.map((d) => d.latency),
        },
        {
            label: 'Total cost',
            value: totals.priced > 0 || totals.runs === 0 ? `$${totals.cost.toFixed(2)}` : '—',
            note: `${totals.priced} priced runs · USD`,
            icon: 'wallet',
            key: 'cost' as const,
            values: series.map((d) => d.cost),
        },
    ];

    const sectionDescription =
        props.current === 'runs'
            ? 'Review executions, generated code, and individual test results.'
            : props.current === 'leaderboard'
              ? 'Compare model accuracy, response time, and evaluation cost.'
              : props.current === 'tasks'
                ? 'Explore the programming tasks available for evaluation.'
                : 'Local and cloud connections available to this workspace.';

    return (
        <>
            <Head title="BenchLab · Coding benchmarks" />
            <div className="bench-shell">
                {menuOpen && (
                    <button
                        type="button"
                        className="mobile-scrim"
                        aria-label="Close navigation"
                        onClick={() => setMenuOpen(false)}
                    />
                )}

                <aside className={`bench-sidebar ${menuOpen ? 'is-open' : ''}`}>
                    <Link className="brand" href="/">
                        <img src="/benchlab.svg" alt="" width={34} height={34} />
                        <span>BenchLab</span>
                    </Link>

                    <div className="sidebar-content">
                        {NAV_GROUPS.map(({ group, items }) => (
                            <div key={group} className="nav-group">
                                <h2>{group}</h2>
                                {items.map(([key, label, icon]) => (
                                    <button
                                        key={key}
                                        type="button"
                                        className={`nav-item ${props.current === key ? 'selected' : ''}`}
                                        aria-current={props.current === key ? 'page' : undefined}
                                        onClick={() => navigate(key)}
                                    >
                                        <Icon name={icon} />
                                        <span>{label}</span>
                                        {props.current === key && <i />}
                                    </button>
                                ))}
                            </div>
                        ))}
                    </div>

                    <div className="sidebar-bottom">
                        <div className="runtime">
                            <span className="runtime-icon">
                                <Icon name="command-line" />
                            </span>
                            <div>
                                <strong>Execution sandbox</strong>
                                <small>
                                    <i /> SQLite + Python + patches
                                </small>
                            </div>
                        </div>

                        <Link className="account-link" href={auth.user ? '/settings/profile' : '/login'}>
                            <span className="avatar">{auth.user?.initials ?? 'G'}</span>
                            <div>
                                <strong>{auth.user?.name ?? 'Guest workspace'}</strong>
                                <small>{auth.user ? 'Account settings' : 'Sign in to your account'}</small>
                            </div>
                            <Icon name="chevron-right" />
                        </Link>
                    </div>
                </aside>

                <div className="bench-work">
                    <header className="bench-topbar">
                        <button
                            type="button"
                            className="mobile-toggle icon-button"
                            aria-label="Open navigation"
                            onClick={() => setMenuOpen(true)}
                        >
                            <Icon name="bars-3" />
                        </button>

                        <div className="crumb">
                            <Icon name="square-3-stack-3d" />
                            <span>Workspace</span>
                            <b>/</b>
                            <strong>{props.sectionName}</strong>
                        </div>

                        <div className="source-control" ref={sourceRef}>
                            <button
                                type="button"
                                className="source-trigger"
                                aria-expanded={sourceOpen}
                                onClick={() => setSourceOpen((prev) => !prev)}
                            >
                                <i className={props.sample ? 'sample-dot' : 'personal-dot'} />
                                {props.sample ? 'Sample workspace' : 'My workspace'}
                                <Icon name="chevron-down" />
                            </button>
                            {sourceOpen && (
                                <div className="source-menu">
                                    <button
                                        type="button"
                                        onClick={() => {
                                            setSourceOpen(false);
                                            visit({ workspace: 'personal', detail: undefined });
                                        }}
                                    >
                                        <Icon name="user-circle" /> My workspace
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => {
                                            setSourceOpen(false);
                                            visit({ workspace: 'sample', detail: undefined });
                                        }}
                                    >
                                        <Icon name="beaker" /> Sample workspace
                                    </button>
                                </div>
                            )}
                        </div>

                        <AppearanceMenu />
                    </header>

                    <main className="bench-main">
                        {props.current === 'overview' ? (
                            <section className="bench-hero">
                                <div className="hero-art" aria-hidden="true" />
                                <div className="hero-content">
                                    <div className="hero-context">
                                        <span /> SQL + Python + patch evaluation suite
                                    </div>
                                    <h1>Benchmark overview</h1>
                                    <p>Measure and compare coding models across real programming tasks.</p>
                                    <div className="hero-actions">
                                        <button type="button" className="bench-primary" onClick={() => openLaunch()}>
                                            <Icon name="plus" />
                                            New benchmark
                                        </button>
                                        <button type="button" className="hero-link" onClick={() => navigate('tasks')}>
                                            Explore tasks <Icon name="arrow-up-right" />
                                        </button>
                                    </div>
                                </div>
                            </section>
                        ) : (
                            <div className="page-heading">
                                <div>
                                    <h1>{props.current === 'providers' ? 'Model providers' : props.sectionName}</h1>
                                    <p>{sectionDescription}</p>
                                </div>
                                <button type="button" className="bench-primary" onClick={() => openLaunch()}>
                                    <Icon name="plus" />
                                    New benchmark
                                </button>
                            </div>
                        )}

                        {(props.current === 'overview' ||
                            props.current === 'runs' ||
                            props.current === 'leaderboard') && (
                            <div className="section-bar">
                                <h2>{props.current === 'overview' ? 'Workspace metrics' : 'Evaluation filters'}</h2>
                                <div className="filters">
                                    {props.current !== 'overview' && (
                                        <select
                                            aria-label="Filter by task"
                                            value={props.taskFilter}
                                            onChange={(event) => visit({ task: event.target.value || undefined })}
                                        >
                                            <option value="">All tasks</option>
                                            {props.tasks.map((item) => (
                                                <option key={item.key} value={item.key}>
                                                    {item.name}
                                                </option>
                                            ))}
                                        </select>
                                    )}
                                    <label className="period-select">
                                        <Icon name="calendar-days" />
                                        <select
                                            aria-label="Time range"
                                            value={props.days}
                                            onChange={(event) => visit({ days: Number(event.target.value) })}
                                        >
                                            <option value={7}>Last 7 days</option>
                                            <option value={14}>Last 14 days</option>
                                            <option value={30}>Last 30 days</option>
                                        </select>
                                        <Icon name="chevron-down" />
                                    </label>
                                </div>
                            </div>
                        )}

                        {props.current === 'overview' && (
                            <>
                                <div className="metrics-grid">
                                    {metrics.map((metric) => (
                                        <article key={metric.key} className={`metric-card metric-${metric.key}`}>
                                            <div className="metric-label">
                                                <span>
                                                    <Icon name={metric.icon} />
                                                </span>
                                                {metric.label}
                                            </div>
                                            <div className="metric-value">
                                                <strong>{metric.value}</strong>
                                                <BenchSparkline values={metric.values} />
                                            </div>
                                            <small>{metric.note}</small>
                                        </article>
                                    ))}
                                </div>

                                <div className="analysis-grid">
                                    <ActivityChart series={props.series} totalRuns={props.totals.runs} />
                                    <LeaderboardPanel
                                        current={props.current}
                                        ranking={props.ranking}
                                        sortBy={props.sortBy}
                                        sortDir={props.sortDir}
                                        onNavigate={navigate}
                                        onSort={sortLeaderboard}
                                    />
                                </div>

                                <RunsPanel
                                    current={props.current}
                                    runs={props.runs}
                                    tasksByKey={tasksByKey}
                                    search={searchInput}
                                    onSearchChange={setSearchInput}
                                    onNavigate={navigate}
                                    onInspect={inspectRun}
                                />
                            </>
                        )}

                        {props.current === 'leaderboard' && (
                            <LeaderboardPanel
                                current={props.current}
                                ranking={props.ranking}
                                sortBy={props.sortBy}
                                sortDir={props.sortDir}
                                onNavigate={navigate}
                                onSort={sortLeaderboard}
                            />
                        )}

                        {props.current === 'runs' && (
                            <RunsPanel
                                current={props.current}
                                runs={props.runs}
                                tasksByKey={tasksByKey}
                                search={searchInput}
                                onSearchChange={setSearchInput}
                                onNavigate={navigate}
                                onInspect={inspectRun}
                            />
                        )}

                        {props.current === 'tasks' && (
                            <div className="library-grid">
                                {props.tasks.map((item) => (
                                    <article key={item.key} className="bench-panel library-card">
                                        <div className="library-icons">
                                            <span className="dialog-icon">
                                                <Icon name="code-bracket" />
                                            </span>
                                            <span className="neutral-pill">{item.level}</span>
                                        </div>
                                        <small className="category">{item.category}</small>
                                        <h2>{item.name}</h2>
                                        <p>{item.prompt}</p>
                                        <div className="library-footer">
                                            <span>
                                                {item.language === 'python'
                                                    ? 'Python'
                                                    : item.language === 'swe'
                                                      ? 'Patch'
                                                      : 'SQLite'}{' '}
                                                · {item.cases} test cases
                                            </span>
                                            <button
                                                type="button"
                                                className="panel-link"
                                                onClick={() => openLaunch(item.key)}
                                            >
                                                Run task <Icon name="arrow-right" />
                                            </button>
                                        </div>
                                    </article>
                                ))}
                            </div>
                        )}

                        {props.current === 'providers' && (
                            <div className="library-grid">
                                {props.providers.map((provider) => (
                                    <article key={provider.name} className="bench-panel library-card">
                                        <div className="library-icons">
                                            <span className="dialog-icon">
                                                <Icon name={provider.icon} />
                                            </span>
                                            <span className="neutral-pill">{provider.status}</span>
                                        </div>
                                        <small className="category">{provider.kind}</small>
                                        <h2>{provider.name}</h2>
                                        <p>{provider.description}</p>
                                        <div className="provider-models">
                                            {provider.models.map((name) => (
                                                <span key={name}>{name}</span>
                                            ))}
                                        </div>
                                    </article>
                                ))}
                            </div>
                        )}
                    </main>
                </div>

                <LaunchBenchmarkModal
                    open={launchOpen}
                    initialTask={launchTask}
                    models={props.models}
                    tasks={props.tasks}
                    canUseProviders={props.canUseProviders}
                    defaultOllamaModel={props.defaultOllamaModel}
                    onClose={() => setLaunchOpen(false)}
                />

                <RunDetailModal
                    run={props.detail}
                    sample={props.sample}
                    tasksByKey={tasksByKey}
                    onClose={closeDetail}
                />
            </div>
        </>
    );
}
