use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("benchmark_runs", |table| {
            table.id();
            table.string("workspace");
            table.string("model_key");
            table.string("model_name");
            table.string("model_id");
            table.string("provider");
            table.string("task");
            table.string("status").default("queued");
            table.integer("passed").default(0);
            table.integer("checks").default(0);
            table.integer("latency_ms").nullable();
            table.integer("input_tokens").nullable();
            table.integer("output_tokens").nullable();
            table.double("cost_usd").nullable();
            table.text("solution").nullable();
            table.json("results").nullable();
            table.string("error").nullable();
            table.timestamps();

            table.index(["workspace", "created_at"]);
        })
        .await
}
