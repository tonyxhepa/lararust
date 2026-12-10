import { Link, useForm } from '@inertiajs/react';
import { useCallback, useEffect, useState } from 'react';
import { Icon } from '@/components/Icons';
import type { BenchmarkRun, ModelSpec, TaskSummary } from '@/types/benchmarks';

interface ProviderCatalogResponse {
    models: string[];
    error: string | null;
}

interface LaunchModalProps {
    open: boolean;
    initialTask: string;
    models: ModelSpec[];
    tasks: TaskSummary[];
    canUseProviders: Record<string, boolean>;
    defaultOllamaModel: string;
    onClose: () => void;
}

export function LaunchBenchmarkModal({
    open,
    initialTask,
    models,
    tasks,
    canUseProviders,
    defaultOllamaModel,
    onClose,
}: LaunchModalProps) {
    const form = useForm({
        model: 'reference',
        task: initialTask,
        ollama_model: defaultOllamaModel,
        omlx_model: '',
        mtplx_model: '',
    });

    const [ollamaModels, setOllamaModels] = useState<string[]>([defaultOllamaModel]);
    const [ollamaLoaded, setOllamaLoaded] = useState(false);
    const [ollamaError, setOllamaError] = useState<string | null>(null);
    const [ollamaLoading, setOllamaLoading] = useState(false);

    const [omlxModels, setOmlxModels] = useState<string[]>([]);
    const [omlxError, setOmlxError] = useState<string | null>(null);
    const [omlxLoading, setOmlxLoading] = useState(false);

    const [mtplxModels, setMtplxModels] = useState<string[]>([]);
    const [mtplxError, setMtplxError] = useState<string | null>(null);
    const [mtplxLoading, setMtplxLoading] = useState(false);

    useEffect(() => {
        if (open) {
            form.clearErrors();
            form.setData('task', initialTask);
        }
    }, [open, initialTask]);

    useEffect(() => {
        if (!open) return;
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') onClose();
        };
        document.addEventListener('keydown', onKeyDown);
        return () => document.removeEventListener('keydown', onKeyDown);
    }, [open, onClose]);

    const fetchProviderModels = useCallback(
        async (provider: 'ollama' | 'omlx' | 'mtplx', refresh = false) => {
            const setLoading =
                provider === 'ollama' ? setOllamaLoading : provider === 'omlx' ? setOmlxLoading : setMtplxLoading;
            setLoading(true);
            try {
                const response = await fetch(`/providers/${provider}/models${refresh ? '?refresh=1' : ''}`, {
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                });
                if (!response.ok) {
                    const message =
                        response.status === 403
                            ? 'Sign in with a verified account to discover local models.'
                            : `Could not list models (HTTP ${response.status}).`;
                    if (provider === 'ollama') {
                        setOllamaError(message);
                    } else if (provider === 'omlx') {
                        setOmlxModels([]);
                        form.setData('omlx_model', '');
                        setOmlxError(message);
                    } else {
                        setMtplxModels([]);
                        form.setData('mtplx_model', '');
                        setMtplxError(message);
                    }
                    return;
                }

                const payload = (await response.json()) as ProviderCatalogResponse;
                if (provider === 'ollama') {
                    setOllamaLoaded(true);
                    setOllamaModels(payload.models);
                    setOllamaError(payload.error);
                    if (payload.models.length > 0 && !payload.models.includes(form.data.ollama_model)) {
                        form.setData('ollama_model', payload.models[0]);
                    }
                } else if (provider === 'omlx') {
                    setOmlxModels(payload.models);
                    setOmlxError(payload.error);
                    form.setData(
                        'omlx_model',
                        payload.models.includes(form.data.omlx_model)
                            ? form.data.omlx_model
                            : (payload.models[0] ?? ''),
                    );
                } else {
                    setMtplxModels(payload.models);
                    setMtplxError(payload.error);
                    form.setData(
                        'mtplx_model',
                        payload.models.includes(form.data.mtplx_model)
                            ? form.data.mtplx_model
                            : (payload.models[0] ?? ''),
                    );
                }
            } catch {
                if (provider === 'ollama') {
                    setOllamaError('Could not load installed Ollama models.');
                } else if (provider === 'omlx') {
                    setOmlxModels([]);
                    form.setData('omlx_model', '');
                    setOmlxError('Could not load oMLX chat models.');
                } else {
                    setMtplxModels([]);
                    form.setData('mtplx_model', '');
                    setMtplxError('Could not load MTPLX chat models.');
                }
            } finally {
                setLoading(false);
            }
        },
        [form],
    );

    const selectedModel = models.find((m) => m.key === form.data.model);
    const canUseSelection = selectedModel ? Boolean(canUseProviders[selectedModel.provider]) : false;

    useEffect(() => {
        if (!open) return;
        if (form.data.model === 'ollama' && !ollamaLoaded && canUseSelection) {
            void fetchProviderModels('ollama', false);
        } else if (form.data.model === 'omlx' && canUseSelection) {
            void fetchProviderModels('omlx', true);
        } else if (form.data.model === 'mtplx' && canUseSelection) {
            void fetchProviderModels('mtplx', true);
        }
    }, [open, form.data.model, canUseSelection, ollamaLoaded]);

    if (!open) return null;

    const selectedTask = tasks.find((t) => t.key === form.data.task);
    const submitDisabled =
        form.processing ||
        (form.data.model === 'omlx' && omlxModels.length === 0) ||
        (form.data.model === 'mtplx' && mtplxModels.length === 0);

    const handleSubmit = (event: React.FormEvent) => {
        event.preventDefault();
        form.post('/benchmarks', {
            preserveScroll: true,
            onSuccess: () => {
                onClose();
            },
        });
    };

    return (
        <div
            className="bench-modal-backdrop"
            role="dialog"
            aria-modal="true"
            aria-labelledby="launch-modal-title"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) onClose();
            }}
        >
            <div className="bench-modal max-w-[30rem]">
                <button
                    type="button"
                    className="icon-button bench-modal-close"
                    aria-label="Close modal"
                    onClick={onClose}
                >
                    <Icon name="x-mark" />
                </button>
                <form onSubmit={handleSubmit} className="space-y-4">
                    <div className="dialog-icon">
                        <Icon name="command-line" />
                    </div>
                    <div>
                        <h2 id="launch-modal-title" className="text-xl font-semibold tracking-tight">
                            New benchmark
                        </h2>
                        <p className="mt-1 text-sm text-[var(--muted)]">Select a model and coding task to evaluate.</p>
                    </div>

                    <div className="bench-field">
                        <label htmlFor="bench-model">Model</label>
                        <select
                            id="bench-model"
                            value={form.data.model}
                            onChange={(event) => form.setData('model', event.target.value)}
                        >
                            {models.map((item) => (
                                <option key={item.key} value={item.key}>
                                    {item.key === 'ollama' || item.key === 'omlx' || item.key === 'mtplx'
                                        ? item.provider
                                        : `${item.name} · ${item.provider}`}
                                </option>
                            ))}
                        </select>
                        {form.errors.model && <p className="bench-field-error">{form.errors.model}</p>}
                    </div>

                    {selectedModel?.provider === 'Ollama' && (
                        <div className="space-y-2.5">
                            <div className="bench-field">
                                <label htmlFor="bench-ollama-model">Installed Ollama model</label>
                                <select
                                    id="bench-ollama-model"
                                    value={form.data.ollama_model}
                                    onChange={(event) => form.setData('ollama_model', event.target.value)}
                                >
                                    {ollamaModels.map((installed) => (
                                        <option key={installed} value={installed}>
                                            {installed}
                                        </option>
                                    ))}
                                </select>
                                {form.errors.ollama_model && (
                                    <p className="bench-field-error">{form.errors.ollama_model}</p>
                                )}
                            </div>
                            <button
                                type="button"
                                className="bench-secondary"
                                disabled={ollamaLoading}
                                onClick={() => void fetchProviderModels('ollama', true)}
                            >
                                {ollamaLoading ? 'Refreshing…' : 'Refresh installed models'}
                            </button>
                            {ollamaError && <p className="form-note">{ollamaError} Showing the configured model.</p>}
                        </div>
                    )}

                    {form.data.model === 'omlx' && canUseSelection && (
                        <div className="space-y-2.5">
                            <div className="bench-field">
                                <label htmlFor="bench-omlx-model">Installed oMLX chat model</label>
                                <select
                                    id="bench-omlx-model"
                                    value={form.data.omlx_model}
                                    disabled={omlxModels.length === 0}
                                    onChange={(event) => form.setData('omlx_model', event.target.value)}
                                >
                                    {omlxModels.length > 0 ? (
                                        omlxModels.map((installed) => (
                                            <option key={installed} value={installed}>
                                                {installed}
                                            </option>
                                        ))
                                    ) : (
                                        <option value="">No models available</option>
                                    )}
                                </select>
                                {form.errors.omlx_model && (
                                    <p className="bench-field-error">{form.errors.omlx_model}</p>
                                )}
                            </div>
                            <button
                                type="button"
                                className="bench-secondary"
                                disabled={omlxLoading}
                                onClick={() => void fetchProviderModels('omlx', true)}
                            >
                                {omlxLoading ? 'Refreshing…' : 'Refresh installed models'}
                            </button>
                            {omlxError && <p className="form-note">{omlxError}</p>}
                        </div>
                    )}

                    {form.data.model === 'mtplx' && canUseSelection && (
                        <div className="space-y-2.5">
                            <div className="bench-field">
                                <label htmlFor="bench-mtplx-model">Installed MTPLX chat model</label>
                                <select
                                    id="bench-mtplx-model"
                                    value={form.data.mtplx_model}
                                    disabled={mtplxModels.length === 0}
                                    onChange={(event) => form.setData('mtplx_model', event.target.value)}
                                >
                                    {mtplxModels.length > 0 ? (
                                        mtplxModels.map((installed) => (
                                            <option key={installed} value={installed}>
                                                {installed}
                                            </option>
                                        ))
                                    ) : (
                                        <option value="">No models available</option>
                                    )}
                                </select>
                                {form.errors.mtplx_model && (
                                    <p className="bench-field-error">{form.errors.mtplx_model}</p>
                                )}
                            </div>
                            <button
                                type="button"
                                className="bench-secondary"
                                disabled={mtplxLoading}
                                onClick={() => void fetchProviderModels('mtplx', true)}
                            >
                                {mtplxLoading ? 'Refreshing…' : 'Refresh installed models'}
                            </button>
                            {mtplxError && <p className="form-note">{mtplxError}</p>}
                        </div>
                    )}

                    {form.data.model === 'reference' ? (
                        <p className="form-note">
                            The built-in reference runs a known solution through the sandbox. No provider credentials
                            are needed.
                        </p>
                    ) : !canUseSelection ? (
                        <p className="form-note">
                            <Link className="text-link" href="/login">
                                Sign in
                            </Link>{' '}
                            with a verified account to evaluate provider models.
                        </p>
                    ) : null}

                    <div className="bench-field">
                        <label htmlFor="bench-task">Programming task</label>
                        <select
                            id="bench-task"
                            value={form.data.task}
                            onChange={(event) => form.setData('task', event.target.value)}
                        >
                            {tasks.map((item) => (
                                <option key={item.key} value={item.key}>
                                    {item.name} · {item.level}
                                </option>
                            ))}
                        </select>
                        {form.errors.task && <p className="bench-field-error">{form.errors.task}</p>}
                    </div>

                    {selectedTask && <p className="form-note">{selectedTask.prompt}</p>}

                    <div className="dialog-footer">
                        <button type="button" className="bench-secondary" onClick={onClose}>
                            Cancel
                        </button>
                        <button className="bench-primary" type="submit" disabled={submitDisabled}>
                            <Icon name="play" />
                            <span>{form.processing ? 'Starting…' : 'Run benchmark'}</span>
                        </button>
                    </div>
                </form>
            </div>
        </div>
    );
}

interface RunDetailModalProps {
    run: BenchmarkRun | null;
    sample: boolean;
    tasksByKey: Record<string, TaskSummary>;
    onClose: () => void;
}

export function RunDetailModal({ run, sample, tasksByKey, onClose }: RunDetailModalProps) {
    useEffect(() => {
        if (!run) return;
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') onClose();
        };
        document.addEventListener('keydown', onKeyDown);
        return () => document.removeEventListener('keydown', onKeyDown);
    }, [run, onClose]);

    if (!run) return null;

    const task = tasksByKey[run.task];
    const codeLabel = task?.language === 'python' ? 'Python' : task?.language === 'swe' ? 'patch' : 'SQL';

    const stats = [
        ['Passed', `${run.passed}/${run.checks}`],
        ['Latency', run.latency_ms === null ? '—' : `${(run.latency_ms / 1000).toFixed(2)} s`],
        ['Cost (USD)', run.cost_usd === null ? '—' : `$${run.cost_usd.toFixed(5)}`],
        ['Input / output tokens', `${run.input_tokens ?? '—'} / ${run.output_tokens ?? '—'}`],
    ] as const;

    return (
        <div
            className="bench-modal-backdrop"
            role="dialog"
            aria-modal="true"
            aria-labelledby="detail-modal-title"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) onClose();
            }}
        >
            <div className="bench-modal max-w-[36rem]">
                <button
                    type="button"
                    className="icon-button bench-modal-close"
                    aria-label="Close modal"
                    onClick={onClose}
                >
                    <Icon name="x-mark" />
                </button>
                <div className="space-y-5">
                    <div className="flex items-center gap-2">
                        <span className={`status status-${run.status}`}>
                            {run.status.charAt(0).toUpperCase() + run.status.slice(1)}
                        </span>
                        {sample && <span className="neutral-pill">Sample data</span>}
                    </div>

                    <div>
                        <h2 id="detail-modal-title" className="text-xl font-semibold tracking-tight">
                            Run #{String(run.id).padStart(4, '0')}
                        </h2>
                        <p className="mt-0.5 text-sm text-[var(--muted)]">
                            {run.model_name} · {task?.name ?? run.task}
                        </p>
                    </div>

                    {run.status === 'failed' ? (
                        <p className="error-note">{run.error ?? 'Evaluation failed.'}</p>
                    ) : run.status === 'queued' || run.status === 'running' ? (
                        <p className="form-note">
                            {run.status === 'queued'
                                ? 'Waiting for a queue worker.'
                                : 'Generating a solution and evaluating test cases…'}
                        </p>
                    ) : null}

                    <dl className="detail-grid">
                        {stats.map(([label, value]) => (
                            <div key={label}>
                                <dt>{label}</dt>
                                <dd>{value}</dd>
                            </div>
                        ))}
                    </dl>

                    {run.results && run.results.length > 0 && (
                        <div>
                            <h3 className="detail-title">Test results</h3>
                            {run.results.map((result, idx) => (
                                <div key={`${result.name}-${idx}`} className="case-result">
                                    <Icon
                                        name={result.passed ? 'check-circle' : 'x-circle'}
                                        className={
                                            result.passed
                                                ? 'size-4 shrink-0 text-emerald-600 dark:text-emerald-400'
                                                : 'size-4 shrink-0 text-red-600 dark:text-red-400'
                                        }
                                    />
                                    <div>
                                        <strong>{result.name}</strong>
                                        <small>{result.message}</small>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}

                    {run.solution && (
                        <div>
                            <h3 className="detail-title">Evaluated {codeLabel}</h3>
                            <pre className="code-sample">{run.solution}</pre>
                        </div>
                    )}

                    {sample && (
                        <p className="form-note">
                            This illustrative run contains summary metrics. Run a benchmark to inspect its code and
                            individual test results.
                        </p>
                    )}
                </div>
            </div>
        </div>
    );
}
