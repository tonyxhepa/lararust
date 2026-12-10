use std::collections::BTreeMap;

use laravel::config::Section;
use serde::Serialize;

#[derive(Debug, Clone, Section)]
pub struct Benchmarks {
    #[env("BENCH_OPENROUTER_KEY")]
    pub openrouter_key: Option<String>,
    #[env("BENCH_OPENCODE_BINARY", default = "opencode")]
    pub opencode_binary: String,
    #[env("BENCH_OMLX_URL", default = "http://127.0.0.1:8800/v1")]
    pub omlx_url: String,
    #[env("BENCH_MTPLX_URL", default = "http://127.0.0.1:8801/v1")]
    pub mtplx_url: String,
    #[env("BENCH_OMLX_KEY")]
    pub omlx_key: Option<String>,
    #[env("BENCH_MTPLX_KEY")]
    pub mtplx_key: Option<String>,
    #[env("BENCH_OMLX_TIMEOUT", default = 180)]
    pub omlx_timeout: u64,
    #[env("BENCH_MTPLX_TIMEOUT", default = 180)]
    pub mtplx_timeout: u64,
    #[env("BENCH_OMLX_MAX_TOKENS", default = 4096)]
    pub omlx_max_tokens: u32,
    #[env("BENCH_MTPLX_MAX_TOKENS", default = 4096)]
    pub mtplx_max_tokens: u32,
    #[env("BENCH_OLLAMA_URL", default = "http://127.0.0.1:11434")]
    pub ollama_url: String,
    #[env("BENCH_OLLAMA_MODEL", default = "qwen2.5-coder:7b")]
    pub ollama_model: String,
    #[env("BENCH_OLLAMA_TIMEOUT", default = 180)]
    pub ollama_timeout: u64,
    #[env("BENCH_OLLAMA_MAX_TOKENS", default = 4096)]
    pub ollama_max_tokens: u32,
    #[env("BENCH_PYTHON_SANDBOX")]
    pub python_sandbox: Option<String>,
    #[env("BENCH_DOCKER", default = "docker")]
    pub docker: String,
    #[env("BENCH_PYTHON_IMAGE", default = "python:3.12-alpine")]
    pub python_image: String,
    #[env("BENCH_PYTHON", default = "python3")]
    pub python: String,
    #[env("BENCH_SWE_TIMEOUT", default = 60)]
    pub swe_timeout: u64,
    #[env("BENCH_ALLOW_LOCAL_GUEST", default = false)]
    pub allow_local_guest: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelSpec {
    pub key: String,
    pub name: String,
    pub provider: String,
    pub family: String,
    pub id: String,
    pub input: f64,
    pub output: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskLanguage {
    Sql,
    Python,
    Swe,
}

#[derive(Debug, Clone)]
pub struct TaskSpec {
    pub key: &'static str,
    pub name: &'static str,
    pub level: &'static str,
    pub category: &'static str,
    pub language: TaskLanguage,
    pub table: &'static str,
    pub cases: usize,
    pub prompt: &'static str,
    pub solution: &'static str,
    pub repo: &'static [(&'static str, &'static str)],
    pub tests: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskSummary {
    pub key: &'static str,
    pub name: &'static str,
    pub level: &'static str,
    pub category: &'static str,
    pub language: TaskLanguage,
    pub cases: usize,
    pub prompt: &'static str,
}

impl From<&TaskSpec> for TaskSummary {
    fn from(task: &TaskSpec) -> Self {
        Self {
            key: task.key,
            name: task.name,
            level: task.level,
            category: task.category,
            language: task.language,
            cases: task.cases,
            prompt: task.prompt,
        }
    }
}

impl Benchmarks {
    pub fn worker_timeout_secs(&self) -> u64 {
        55.max(self.ollama_timeout)
            .max(self.omlx_timeout)
            .max(self.mtplx_timeout)
            .max(self.swe_timeout)
            + 80
    }

    pub fn openrouter_key(&self) -> Option<&str> {
        non_empty(&self.openrouter_key)
    }

    pub fn omlx_key(&self) -> Option<&str> {
        non_empty(&self.omlx_key)
    }

    pub fn mtplx_key(&self) -> Option<&str> {
        non_empty(&self.mtplx_key)
    }

    pub fn use_native_python_sandbox(&self) -> bool {
        match non_empty(&self.python_sandbox) {
            Some(mode) => mode.eq_ignore_ascii_case("native"),
            None => cfg!(target_os = "macos"),
        }
    }

    pub fn models(&self) -> Vec<ModelSpec> {
        vec![
            ModelSpec {
                key: "claude".into(),
                name: "Claude Sonnet 4".into(),
                provider: "OpenRouter".into(),
                family: "Anthropic".into(),
                id: "anthropic/claude-sonnet-4".into(),
                input: 3.0,
                output: 15.0,
            },
            ModelSpec {
                key: "gpt".into(),
                name: "GPT-4.1".into(),
                provider: "OpenRouter".into(),
                family: "OpenAI".into(),
                id: "openai/gpt-4.1".into(),
                input: 2.0,
                output: 8.0,
            },
            ModelSpec {
                key: "gemini".into(),
                name: "Gemini 2.5 Pro".into(),
                provider: "OpenRouter".into(),
                family: "Google".into(),
                id: "google/gemini-2.5-pro".into(),
                input: 1.25,
                output: 10.0,
            },
            ModelSpec {
                key: "deepseek".into(),
                name: "DeepSeek V3".into(),
                provider: "OpenRouter".into(),
                family: "DeepSeek".into(),
                id: "deepseek/deepseek-chat-v3-0324".into(),
                input: 0.27,
                output: 1.1,
            },
            ModelSpec {
                key: "oc-deepseek".into(),
                name: "DeepSeek V4.1 Flash Free".into(),
                provider: "OpenCode".into(),
                family: "DeepSeek".into(),
                id: "opencode/deepseek-v4.1-flash-free".into(),
                input: 0.0,
                output: 0.0,
            },
            ModelSpec {
                key: "oc-mimo".into(),
                name: "MiMo V2.6 Flash Free".into(),
                provider: "OpenCode".into(),
                family: "Xiaomi".into(),
                id: "opencode/mimo-v2.6-flash-free".into(),
                input: 0.0,
                output: 0.0,
            },
            ModelSpec {
                key: "oc-nemotron".into(),
                name: "Nemotron 3.5 Lightning Free".into(),
                provider: "OpenCode".into(),
                family: "NVIDIA".into(),
                id: "opencode/nemotron-3.5-lightning-free".into(),
                input: 0.0,
                output: 0.0,
            },
            ModelSpec {
                key: "ollama".into(),
                name: self.ollama_model.clone(),
                provider: "Ollama".into(),
                family: "Local model".into(),
                id: self.ollama_model.clone(),
                input: 0.0,
                output: 0.0,
            },
            ModelSpec {
                key: "omlx".into(),
                name: "oMLX".into(),
                provider: "oMLX".into(),
                family: "Local model".into(),
                id: String::new(),
                input: 0.0,
                output: 0.0,
            },
            ModelSpec {
                key: "mtplx".into(),
                name: "MTPLX".into(),
                provider: "MTPLX".into(),
                family: "Local model".into(),
                id: String::new(),
                input: 0.0,
                output: 0.0,
            },
            ModelSpec {
                key: "reference".into(),
                name: "Reference solution".into(),
                provider: "Built-in".into(),
                family: "Reference runner".into(),
                id: "reference-sql-v1".into(),
                input: 0.0,
                output: 0.0,
            },
        ]
    }

    pub fn model(&self, key: &str) -> Option<ModelSpec> {
        self.models().into_iter().find(|model| model.key == key)
    }

    pub fn model_map(&self) -> BTreeMap<String, ModelSpec> {
        self.models().into_iter().map(|m| (m.key.clone(), m)).collect()
    }
}

pub fn schema(table: &str) -> Option<&'static str> {
    match table {
        "orders" => Some(
            "CREATE TABLE orders (id INTEGER PRIMARY KEY, customer TEXT NOT NULL, region TEXT NOT NULL, amount INTEGER NOT NULL, status TEXT NOT NULL);",
        ),
        "bookings" => Some(
            "CREATE TABLE bookings (id INTEGER PRIMARY KEY, room TEXT NOT NULL, starts INTEGER NOT NULL, ends INTEGER NOT NULL CHECK (ends > starts));",
        ),
        "dependencies" => Some(
            "CREATE TABLE dependencies (prerequisite TEXT NOT NULL, dependent TEXT NOT NULL, delay INTEGER NOT NULL CHECK (delay > 0), PRIMARY KEY (prerequisite, dependent));",
        ),
        "purchases" => Some(
            "CREATE TABLE purchases (id INTEGER PRIMARY KEY, customer TEXT NOT NULL, day INTEGER NOT NULL, amount INTEGER NOT NULL);",
        ),
        _ => None,
    }
}

pub fn tasks() -> &'static [TaskSpec] {
    TASKS
}

pub fn find_task(key: &str) -> Option<&'static TaskSpec> {
    TASKS.iter().find(|task| task.key == key)
}

pub fn sorted_tasks() -> Vec<&'static TaskSpec> {
    let mut list: Vec<&'static TaskSpec> = TASKS.iter().collect();
    list.sort_by(|a, b| {
        level_rank(a.level)
            .cmp(&level_rank(b.level))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

fn level_rank(level: &str) -> u8 {
    match level {
        "Easy" => 0,
        "Medium" => 1,
        "Hard" => 2,
        "Expert" => 3,
        _ => 4,
    }
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

const TASKS: &[TaskSpec] = &[
    TaskSpec {
        key: "py_schedule",
        name: "Dependency build scheduler",
        level: "Expert",
        category: "Topological scheduling",
        language: TaskLanguage::Python,
        table: "orders",
        cases: 6,
        prompt: "Read one JSON object from stdin with durations (node names mapped to nonnegative integer durations) and edges ([prerequisite, dependent] pairs). All edge endpoints exist. Deduplicate edges. With unlimited parallel workers, compute each node's earliest start and finish after all prerequisites finish. Include isolated and zero-duration nodes. Output JSON rows [node, start, finish] sorted by node. If any cycle exists, output {\"error\":\"cycle\"} instead. Empty input graph returns [].",
        solution: include_str!("../../resources/python/schedule.py"),
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "py_intervals",
        name: "Concurrent interval analyzer",
        level: "Hard",
        category: "Sweep line",
        language: TaskLanguage::Python,
        table: "orders",
        cases: 6,
        prompt: "Read a JSON array of [room, start, end] bookings from stdin; start and end are integers with start < end. Bookings occupy [start,end). For each room output [room, peak concurrency, earliest peak tick, total duration at peak], sorted by room. Sum the durations of ALL peak periods, even disjoint ones. Duplicate bookings count separately; process simultaneous arrivals and departures together. Empty input returns []. Use an event sweep, not iteration over every tick. Print only JSON.",
        solution: include_str!("../../resources/python/intervals.py"),
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "py_ledger",
        name: "Idempotent transfer ledger",
        level: "Hard",
        category: "Stateful reconciliation",
        language: TaskLanguage::Python,
        table: "orders",
        cases: 6,
        prompt: "Read JSON with balances (account names to nonnegative integer cents) and transfers ([id, source, target, integer amount] rows) from stdin. Process in input order. Only the first occurrence of each id counts, even if rejected; ignore later duplicates entirely. Reject transfers with unknown accounts, amount <= 0, or insufficient source balance. Otherwise debit source and credit target atomically. A self-transfer is valid only if the same validations pass, and leaves the balance unchanged. Output {\"balances\": [[account, balance], ...], \"rejected\": [id, ...]}; sort balances by account and retain rejection order. Print only JSON.",
        solution: include_str!("../../resources/python/ledger.py"),
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "swe_kanban",
        name: "Kanban board move bugs",
        level: "Hard",
        category: "Bug fix",
        language: TaskLanguage::Swe,
        table: "orders",
        cases: 6,
        prompt: "move_card in kanban.py has three bugs: it checks the target column's WIP limit even when reordering within the same column, it never updates card.column after a move, and negative position values use Python's negative list indexing instead of clamping to index 0. Fix move_card so same-column reorders succeed at capacity, card.column matches the destination column, and integer position values clamp to [0, len(dest)] after removing the card from its source column (None appends to the end). Keep Card, KanbanBoard, and all method signatures unchanged.",
        solution: include_str!("../../resources/swe/swe_kanban/solution.patch"),
        repo: &[("kanban.py", include_str!("../../resources/swe/swe_kanban/repo/kanban.py"))],
        tests: Some(include_str!("../../resources/swe/swe_kanban/tests.py")),
    },
    TaskSpec {
        key: "swe_retry",
        name: "Retry helper off-by-one",
        level: "Hard",
        category: "Bug fix",
        language: TaskLanguage::Swe,
        table: "orders",
        cases: 5,
        prompt: "retry.py calls an operation one time too few, so even a single allowed attempt raises instead of returning a value. Fix retry_call so it makes at most `attempts` calls, returns the first successful value, and raises the last exception only after all attempts are used (or immediately for zero or negative attempts). Keep the public signature unchanged.",
        solution: include_str!("../../resources/swe/swe_retry/solution.patch"),
        repo: &[("retry.py", include_str!("../../resources/swe/swe_retry/repo/retry.py"))],
        tests: Some(include_str!("../../resources/swe/swe_retry/tests.py")),
    },
    TaskSpec {
        key: "swe_cart",
        name: "Cart total ignores quantity",
        level: "Medium",
        category: "Bug fix",
        language: TaskLanguage::Swe,
        table: "orders",
        cases: 4,
        prompt: "cart_total in cart.py adds unit prices and ignores Item.quantity. Fix it so every line contributes price times quantity, the optional discount is subtracted, and the total never goes below zero. Keep the Item dataclass and cart_total signature unchanged.",
        solution: include_str!("../../resources/swe/swe_cart/solution.patch"),
        repo: &[("cart.py", include_str!("../../resources/swe/swe_cart/repo/cart.py"))],
        tests: Some(include_str!("../../resources/swe/swe_cart/tests.py")),
    },
    TaskSpec {
        key: "sessions",
        name: "Customer purchase sessions",
        level: "Expert",
        category: "Sessionization",
        language: TaskLanguage::Sql,
        table: "purchases",
        cases: 4,
        prompt: "Aggregate purchases into active customer-days, including zero amounts. Consecutive active days belong to the same session when the gap is at most 2 days; a gap greater than 2 starts a new session. Return customer, session start day, end day, number of distinct active days, and total amount. Sort by customer then session start.",
        solution: "WITH daily AS (\n    SELECT customer, day, SUM(amount) AS amount FROM purchases GROUP BY customer, day\n), previous AS (\n    SELECT *, LAG(day) OVER (PARTITION BY customer ORDER BY day) AS prior FROM daily\n), sessions AS (\n    SELECT *, SUM(CASE WHEN prior IS NULL OR day - prior > 2 THEN 1 ELSE 0 END)\n        OVER (PARTITION BY customer ORDER BY day) AS session FROM previous\n)\nSELECT customer, MIN(day), MAX(day), COUNT(*), SUM(amount)\nFROM sessions GROUP BY customer, session ORDER BY customer, MIN(day)",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "booking_gaps",
        name: "Internal room availability",
        level: "Hard",
        category: "Interval complements",
        language: TaskLanguage::Sql,
        table: "bookings",
        cases: 4,
        prompt: "Bookings occupy [starts,ends). For each room return every maximal positive-length gap between its first booking start and last booking end. Nested, overlapping and touching bookings leave no gap. Return room, gap start, gap end, and duration, sorted by room then gap start. Rooms without gaps produce no rows.",
        solution: "WITH boundaries AS (\n    SELECT *, MAX(ends) OVER (PARTITION BY room ORDER BY starts, id\n        ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS prior_end\n    FROM bookings\n)\nSELECT room, prior_end, starts, starts - prior_end FROM boundaries\nWHERE starts > prior_end ORDER BY room, prior_end",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "revenue",
        name: "Revenue by region",
        level: "Easy",
        category: "Aggregation",
        language: TaskLanguage::Sql,
        table: "orders",
        cases: 4,
        prompt: "Return region and total amount for paid orders only, grouped by region. Order by total descending, then region ascending.",
        solution: "SELECT region, SUM(amount) AS total FROM orders WHERE status = 'paid' GROUP BY region ORDER BY total DESC, region",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "repeat",
        name: "Repeat customers",
        level: "Medium",
        category: "Filtering",
        language: TaskLanguage::Sql,
        table: "orders",
        cases: 4,
        prompt: "Find customers with at least two paid orders. Return the customer and number of paid orders, ordered by count descending and then customer ascending.",
        solution: "SELECT customer, COUNT(*) AS n FROM orders WHERE status = 'paid' GROUP BY customer HAVING COUNT(*) >= 2 ORDER BY n DESC, customer",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "latest",
        name: "Latest customer order",
        level: "Medium",
        category: "Window functions",
        language: TaskLanguage::Sql,
        table: "orders",
        cases: 4,
        prompt: "Return customer, id, and amount for the most recent order of each customer. Larger ids are newer. Sort by customer ascending.",
        solution: "SELECT customer, id, amount FROM (SELECT *, ROW_NUMBER() OVER (PARTITION BY customer ORDER BY id DESC) AS seq FROM orders) WHERE seq = 1 ORDER BY customer",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "ranking",
        name: "Regional sales ranking",
        level: "Hard",
        category: "Ranking",
        language: TaskLanguage::Sql,
        table: "orders",
        cases: 4,
        prompt: "For each region, rank customers by total paid amount descending using dense ranks. Return region, customer, total paid amount, and rank. Order by region, rank, then customer ascending.",
        solution: "SELECT region, customer, SUM(amount) AS total, DENSE_RANK() OVER (PARTITION BY region ORDER BY SUM(amount) DESC) AS pos FROM orders WHERE status = 'paid' GROUP BY region, customer ORDER BY region, pos, customer",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "coverage",
        name: "Merge booking intervals",
        level: "Hard",
        category: "Interval merging",
        language: TaskLanguage::Sql,
        table: "bookings",
        cases: 4,
        prompt: "Each booking occupies [starts, ends). For each room, merge all overlapping or touching bookings into maximal uninterrupted intervals. Return room, start, end, and the number of original bookings in each interval. Order by room, then start.",
        solution: "WITH boundaries AS (\n    SELECT *, MAX(ends) OVER (\n        PARTITION BY room ORDER BY starts, id\n        ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING\n    ) AS prior_end FROM bookings\n), islands AS (\n    SELECT *, SUM(CASE WHEN prior_end IS NULL OR starts > prior_end THEN 1 ELSE 0 END)\n        OVER (PARTITION BY room ORDER BY starts, id) AS island\n    FROM boundaries\n)\nSELECT room, MIN(starts), MAX(ends), COUNT(*) FROM islands\nGROUP BY room, island ORDER BY room, MIN(starts)",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "streak",
        name: "Longest purchase streak",
        level: "Hard",
        category: "Gaps and islands",
        language: TaskLanguage::Sql,
        table: "purchases",
        cases: 4,
        prompt: "A customer is active on every integer day with one or more purchases, including zero-amount purchases. Find each customer’s longest streak of consecutive active days. Break ties by earliest start. Return customer, first day, last day, and streak length, ordered by customer.",
        solution: "WITH days AS (\n    SELECT DISTINCT customer, day FROM purchases\n), islands AS (\n    SELECT *, day - ROW_NUMBER() OVER (PARTITION BY customer ORDER BY day) AS island\n    FROM days\n), streaks AS (\n    SELECT customer, MIN(day) AS first_day, MAX(day) AS last_day, COUNT(*) AS length\n    FROM islands GROUP BY customer, island\n), ranked AS (\n    SELECT *, ROW_NUMBER() OVER (PARTITION BY customer ORDER BY length DESC, first_day) AS position\n    FROM streaks\n)\nSELECT customer, first_day, last_day, length FROM ranked WHERE position = 1 ORDER BY customer",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "prerequisites",
        name: "Transitive prerequisites",
        level: "Hard",
        category: "Graph traversal",
        language: TaskLanguage::Sql,
        table: "dependencies",
        cases: 4,
        prompt: "The dependencies form a directed acyclic graph. For each dependent, find every distinct direct or indirect prerequisite and its minimum distance in edges. Ignore delay. Return dependent, prerequisite, and distance, sorted by dependent then prerequisite.",
        solution: "WITH RECURSIVE paths(prerequisite, dependent, hops) AS (\n    SELECT prerequisite, dependent, 1 FROM dependencies\n    UNION\n    SELECT p.prerequisite, d.dependent, p.hops + 1\n    FROM paths p JOIN dependencies d ON d.prerequisite = p.dependent\n)\nSELECT dependent, prerequisite, MIN(hops) FROM paths\nGROUP BY dependent, prerequisite ORDER BY dependent, prerequisite",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "occupancy",
        name: "Peak room occupancy",
        level: "Expert",
        category: "Sweep line",
        language: TaskLanguage::Sql,
        table: "bookings",
        cases: 4,
        prompt: "Each booking occupies [starts, ends). For each room, consider the intervals between consecutive distinct booking boundary ticks (all starts and ends). Occupancy during an interval beginning at t is the number of bookings with starts <= t and ends > t. Find the peak interval occupancy for each room. Keep every interval at the room’s peak. Over those rows compute MIN(start_tick) and SUM(duration) independently: the sum includes later peak intervals too. Duration is next tick minus start tick. Return room, peak occupancy, earliest peak tick, and total peak duration, ordered by room. Write one complete SQLite WITH ... SELECT statement. Include every common table expression in the answer. The interval rows should expose the room, start tick, duration, and occupancy for use by the final aggregation.",
        solution: "WITH events AS (\n    SELECT room, starts AS tick, 1 AS delta FROM bookings\n    UNION ALL SELECT room, ends, -1 FROM bookings\n), changes AS (\n    SELECT room, tick, SUM(delta) AS delta FROM events GROUP BY room, tick\n), spans AS (\n    SELECT room, tick, SUM(delta) OVER (PARTITION BY room ORDER BY tick) AS occupied,\n        LEAD(tick) OVER (PARTITION BY room ORDER BY tick) - tick AS duration\n    FROM changes\n), peaks AS (\n    SELECT *, MAX(occupied) OVER (PARTITION BY room) AS peak FROM spans\n)\nSELECT room, peak, MIN(tick), SUM(duration) FROM peaks\nWHERE occupied = peak GROUP BY room, peak ORDER BY room",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "critical_paths",
        name: "Critical build paths",
        level: "Expert",
        category: "Weighted graphs",
        language: TaskLanguage::Sql,
        table: "dependencies",
        cases: 4,
        prompt: "In this directed acyclic graph, each edge adds its delay to a build path. Sources have no incoming edges and terminal targets have no outgoing edges. For each terminal target, return its name, the greatest total delay from any source, and the number of distinct source-to-target paths tied at that delay. Sort by target.",
        solution: "WITH RECURSIVE paths(node, elapsed) AS (\n    SELECT DISTINCT prerequisite, 0 FROM dependencies AS d\n    WHERE NOT EXISTS (SELECT 1 FROM dependencies WHERE dependent = d.prerequisite)\n    UNION ALL\n    SELECT d.dependent, p.elapsed + d.delay FROM paths p\n    JOIN dependencies d ON d.prerequisite = p.node\n), terminals AS (\n    SELECT node, elapsed, MAX(elapsed) OVER (PARTITION BY node) AS longest\n    FROM paths WHERE NOT EXISTS (SELECT 1 FROM dependencies WHERE prerequisite = paths.node)\n)\nSELECT node, longest, COUNT(*) FROM terminals\nWHERE elapsed = longest GROUP BY node, longest ORDER BY node",
        repo: &[],
        tests: None,
    },
    TaskSpec {
        key: "median",
        name: "Rolling spending median",
        level: "Expert",
        category: "Rolling statistics",
        language: TaskLanguage::Sql,
        table: "purchases",
        cases: 4,
        prompt: "Sum purchases per customer and integer day. For each active customer-day D, find the median of that customer’s daily totals on active days from D−6 through D inclusive. Skip missing days, include zero totals, and average the middle two values for even counts. Return customer, day, and median, ordered by customer then day.",
        solution: "WITH daily AS (\n    SELECT customer, day, SUM(amount) AS spend FROM purchases GROUP BY customer, day\n), ranked AS (\n    SELECT d.customer, d.day, h.spend,\n        ROW_NUMBER() OVER (PARTITION BY d.customer, d.day ORDER BY h.spend, h.day) AS position,\n        COUNT(*) OVER (PARTITION BY d.customer, d.day) AS size\n    FROM daily d JOIN daily h ON h.customer = d.customer AND h.day BETWEEN d.day - 6 AND d.day\n)\nSELECT customer, day, AVG(spend) FROM ranked\nWHERE position IN ((size + 1) / 2, (size + 2) / 2)\nGROUP BY customer, day ORDER BY customer, day",
        repo: &[],
        tests: None,
    },
];
