export interface SharedUser {
    id: number;
    name: string;
    email: string;
    initials: string;
    verified: boolean;
}

export interface SharedProps {
    name: string;
    auth: {
        user: SharedUser | null;
    };
    status: string | null;
    [key: string]: unknown;
}

export interface ModelSpec {
    key: string;
    name: string;
    provider: string;
    family: string;
    id: string;
    input: number;
    output: number;
}

export type TaskLanguage = 'sql' | 'python' | 'swe';

export interface TaskSummary {
    key: string;
    name: string;
    level: string;
    category: string;
    language: TaskLanguage;
    cases: number;
    prompt: string;
}

export interface ProviderCard {
    name: string;
    icon: string;
    kind: string;
    status: string;
    description: string;
    models: string[];
}

export interface DailyPoint {
    label: string;
    runs: number;
    accuracy: number;
    latency: number;
    cost: number;
}

export interface Totals {
    runs: number;
    passed: number;
    checks: number;
    latency: number | null;
    cost: number;
    priced: number;
    models: number;
}

export interface RankingEntry {
    model_key: string;
    model_id: string;
    model_name: string;
    provider: string;
    family: string;
    runs: number;
    accuracy: number;
    latency: number;
    cost: number;
    priced: number;
}

export interface CaseResult {
    name: string;
    passed: boolean;
    message: string;
}

export interface BenchmarkRun {
    id: number;
    workspace: string;
    model_key: string;
    model_name: string;
    model_id: string;
    provider: string;
    task: string;
    status: 'queued' | 'running' | 'completed' | 'failed';
    passed: number;
    checks: number;
    latency_ms: number | null;
    input_tokens: number | null;
    output_tokens: number | null;
    cost_usd: number | null;
    solution: string | null;
    results: CaseResult[] | null;
    error: string | null;
    created_at_display: string;
}

export interface PaginationLink {
    url: string | null;
    label: string;
    active: boolean;
}

export interface RunsPage {
    data: BenchmarkRun[];
    current_page: number;
    last_page: number;
    total: number;
    links: PaginationLink[];
}

export type SectionKey = 'overview' | 'leaderboard' | 'runs' | 'tasks' | 'providers';
export type SortColumn = 'model' | 'runs' | 'latency' | 'cost' | 'accuracy';

export interface BenchmarksPageProps {
    current: SectionKey;
    sectionName: string;
    source: 'auto' | 'personal' | 'sample';
    sample: boolean;
    days: 7 | 14 | 30;
    taskFilter: string;
    search: string;
    sortBy: SortColumn;
    sortDir: 'asc' | 'desc';
    models: ModelSpec[];
    tasks: TaskSummary[];
    providers: ProviderCard[];
    canUseProviders: Record<string, boolean>;
    defaultOllamaModel: string;
    series: DailyPoint[];
    ranking: RankingEntry[];
    totals: Totals;
    runs: RunsPage;
    detail: BenchmarkRun | null;
    pending: boolean;
}
