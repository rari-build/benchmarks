use anyhow::{Context, Result, ensure};
use clap::Parser;
use rari_benchmark::{latest, time_utils};
use serde_json::{Map, Value, json};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tokio::fs;
use tokio::process::Command;

const RESULT_KINDS: [&str; 4] = ["buildtimes", "performance", "loadtest", "streaming"];

#[derive(Parser, Debug)]
#[command(name = "report")]
#[command(about = "Combine repeated benchmark runs into medians and a Markdown summary")]
struct Args {
    /// Folder holding one folder of results per run
    #[arg(long)]
    runs_dir: PathBuf,
    #[arg(long, default_value = "results")]
    results_dir: PathBuf,
    /// Where to write the Markdown summary
    #[arg(long)]
    summary: PathBuf,
    /// Name of the machine the benchmarks ran on
    #[arg(long, default_value = "local")]
    runner: String,
}

struct Metric {
    name: &'static str,
    kind: &'static str,
    pointer: &'static str,
    unit: &'static str,
}

const METRICS: [Metric; 9] = [
    Metric {
        name: "Build time",
        kind: "buildtimes",
        pointer: "/duration_ms",
        unit: "ms",
    },
    Metric {
        name: "Homepage average",
        kind: "performance",
        pointer: "/Homepage (All Components)/avg",
        unit: "ms",
    },
    Metric {
        name: "Homepage p95",
        kind: "performance",
        pointer: "/Homepage (All Components)/p95",
        unit: "ms",
    },
    Metric {
        name: "Load throughput",
        kind: "loadtest",
        pointer: "/requests/average",
        unit: "req/s",
    },
    Metric {
        name: "Load latency average",
        kind: "loadtest",
        pointer: "/latency/average",
        unit: "ms",
    },
    Metric {
        name: "Load latency p95",
        kind: "loadtest",
        pointer: "/latency/p95",
        unit: "ms",
    },
    Metric {
        name: "Load errors (worst run)",
        kind: "loadtest",
        pointer: "/errors",
        unit: "errors",
    },
    Metric {
        name: "Streaming TTFB",
        kind: "streaming",
        pointer: "/profile/ttfb_ms",
        unit: "ms",
    },
    Metric {
        name: "Streaming first content",
        kind: "streaming",
        pointer: "/profile/firstContentChunk_ms",
        unit: "ms",
    },
];

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match (values.get(middle), values.len().is_multiple_of(2)) {
        (Some(upper), true) => f64::midpoint(values[middle - 1], *upper),
        (Some(value), false) => *value,
        (None, _) => 0.0,
    }
}

fn combine_numbers(key: &str, values: Vec<f64>) -> f64 {
    match key {
        "errors" | "timeouts" | "warnings" => values.into_iter().fold(0.0, f64::max),
        "successRate" | "successful" => values.into_iter().fold(f64::INFINITY, f64::min),
        _ => median(values),
    }
}

fn to_json_number(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

fn combine(key: &str, values: &[&Value]) -> Value {
    if let Some(numbers) = values
        .iter()
        .map(|v| v.as_f64())
        .collect::<Option<Vec<_>>>()
        && !numbers.is_empty()
    {
        return to_json_number(combine_numbers(key, numbers));
    }
    if let Some(objects) = values
        .iter()
        .map(|v| v.as_object())
        .collect::<Option<Vec<_>>>()
        && let Some(first) = objects.first()
    {
        return first
            .keys()
            .map(|key| {
                let fields: Vec<&Value> = objects.iter().filter_map(|o| o.get(key)).collect();
                (key.clone(), combine(key, &fields))
            })
            .collect::<Map<_, _>>()
            .into();
    }
    values.last().map_or(Value::Null, |v| (*v).clone())
}

async fn run_folders(runs_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut folders = Vec::new();
    let mut entries = fs::read_dir(runs_dir)
        .await
        .with_context(|| format!("Failed to read {}", runs_dir.display()))?;
    while let Some(entry) = entries.next_entry().await? {
        if entry.path().is_dir() {
            folders.push(entry.path());
        }
    }
    folders.sort();
    ensure!(!folders.is_empty(), "No runs in {}", runs_dir.display());
    Ok(folders)
}

async fn read_json(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path)
        .await
        .with_context(|| format!("Failed to read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("Invalid JSON in {}", path.display()))
}

async fn read_result(run: &Path, kind: &str) -> Result<Value> {
    let prefix = format!("{kind}-");
    let mut entries = fs::read_dir(run).await?;
    while let Some(entry) = entries.next_entry().await? {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            return read_json(&entry.path()).await;
        }
    }
    anyhow::bail!("No {kind} results in {}", run.display())
}

fn check_complete(kind: &str, result: &Value) -> Result<()> {
    for framework in ["rari", "nextjs"] {
        let side = &result[framework];
        match kind {
            "buildtimes" => ensure!(
                side["success"].as_bool() == Some(true),
                "{framework} build failed"
            ),
            "streaming" => ensure!(
                side["profile"].is_object() && side["throughput"].is_object(),
                "{framework} streaming results are incomplete"
            ),
            _ => ensure!(side.is_object(), "{framework} has no {kind} results"),
        }
    }
    Ok(())
}

async fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().await.ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

async fn cpu_model() -> Option<String> {
    if let Ok(info) = fs::read_to_string("/proc/cpuinfo").await {
        return info
            .lines()
            .find_map(|line| line.strip_prefix("model name")?.split_once(':'))
            .map(|(_, model)| model.trim().to_string());
    }
    command_output("sysctl", &["-n", "machdep.cpu.brand_string"]).await
}

async fn memory_gb() -> Option<u64> {
    if let Ok(info) = fs::read_to_string("/proc/meminfo").await {
        let line = info.lines().find(|line| line.starts_with("MemTotal:"))?;
        let kib: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
        return Some((kib / 1_048_576.0).round() as u64);
    }
    let bytes: u64 = command_output("sysctl", &["-n", "hw.memsize"])
        .await?
        .parse()
        .ok()?;
    Some(bytes >> 30)
}

async fn package_version(package_json: &str) -> Result<Value> {
    Ok(read_json(Path::new(package_json)).await?["version"].clone())
}

async fn environment(runner: &str, runs: usize) -> Result<Value> {
    Ok(json!({
        "runner": runner,
        "cpu": cpu_model().await,
        "cores": std::thread::available_parallelism()?.get(),
        "memory_gb": memory_gb().await,
        "os": command_output("uname", &["-srm"]).await,
        "node": command_output("node", &["--version"]).await,
        "rari": package_version("apps/rari/node_modules/rari/package.json").await?,
        "nextjs": package_version("apps/nextjs/node_modules/next/package.json").await?,
        "runs": runs,
    }))
}

fn describe(metric: &Metric, framework: &str, runs: &[Value], combined: &Value) -> String {
    let pointer = format!("/{framework}{}", metric.pointer);
    let Some(value) = combined.pointer(&pointer).and_then(Value::as_f64) else {
        return "—".to_string();
    };
    let values: Vec<f64> = runs
        .iter()
        .filter_map(|run| run.pointer(&pointer)?.as_f64())
        .collect();
    let lowest = values.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let digits = usize::from(value.fract() != 0.0) * 2;
    format!(
        "{value:.digits$} {} ({lowest:.digits$}–{highest:.digits$})",
        metric.unit
    )
}

fn environment_lines(environment: &Value) -> Result<String> {
    let text = |key: &str| match &environment[key] {
        Value::String(text) => text.clone(),
        Value::Null => "unknown".to_string(),
        other => other.to_string(),
    };
    let mut lines = String::new();
    writeln!(
        lines,
        "- rari {}, Next.js {}, Node {}",
        text("rari"),
        text("nextjs"),
        text("node")
    )?;
    writeln!(
        lines,
        "- {}: {}, {} cores, {} GB, {}",
        text("runner"),
        text("cpu"),
        text("cores"),
        text("memory_gb"),
        text("os")
    )?;
    writeln!(
        lines,
        "- Median of {} runs, with the lowest and highest in brackets. Half the runs test Next.js first.",
        text("runs")
    )?;
    Ok(lines)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let folders = run_folders(&args.runs_dir).await?;
    let now = SystemTime::now();
    let date = time_utils::format_date(now);
    let environment = environment(&args.runner, folders.len()).await?;

    fs::create_dir_all(&args.results_dir).await?;
    let mut summary = format!(
        "## Benchmark results\n\n{}\n| Metric | rari | Next.js |\n| --- | --- | --- |\n",
        environment_lines(&environment)?
    );

    for kind in RESULT_KINDS {
        let mut runs = Vec::new();
        for folder in &folders {
            let result = read_result(folder, kind).await?;
            check_complete(kind, &result)?;
            runs.push(result);
        }
        let mut combined = combine("", &runs.iter().collect::<Vec<_>>());
        for metric in METRICS.iter().filter(|metric| metric.kind == kind) {
            writeln!(
                summary,
                "| {} | {} | {} |",
                metric.name,
                describe(metric, "rari", &runs, &combined),
                describe(metric, "nextjs", &runs, &combined)
            )?;
        }
        combined["environment"] = environment.clone();
        let json = format!("{}\n", serde_json::to_string_pretty(&combined)?);
        fs::write(args.results_dir.join(format!("{kind}-{date}.json")), json).await?;
    }

    let mut latest_runs = Vec::new();
    for folder in &folders {
        latest_runs.push(read_json(&folder.join("latest.json")).await?);
    }
    let mut combined = combine("", &latest_runs.iter().collect::<Vec<_>>());
    combined["environment"] = environment;
    latest::write_latest(&args.results_dir, &combined).await?;

    fs::write(&args.summary, &summary).await?;
    println!("{summary}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_become_medians_and_text_is_kept() {
        let runs = [
            json!({ "a": { "ms": 1.0 }, "size": "5 kB" }),
            json!({ "a": { "ms": 9.0 }, "size": "5 kB" }),
            json!({ "a": { "ms": 2.0 }, "size": "5 kB" }),
        ];
        let combined = combine("", &runs.iter().collect::<Vec<_>>());
        assert_eq!(combined, json!({ "a": { "ms": 2 }, "size": "5 kB" }));
    }

    #[test]
    fn an_even_number_of_runs_uses_the_middle_two() {
        assert!((median(vec![4.0, 1.0, 2.0, 100.0]) - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn errors_in_one_run_are_not_hidden() {
        let runs = [
            json!({ "errors": 0, "successRate": 100 }),
            json!({ "errors": 3, "successRate": 90 }),
            json!({ "errors": 0, "successRate": 100 }),
        ];
        let combined = combine("", &runs.iter().collect::<Vec<_>>());
        assert_eq!(combined, json!({ "errors": 3, "successRate": 90 }));
    }

    #[test]
    fn failed_builds_are_rejected() {
        let result = json!({ "rari": { "success": true }, "nextjs": { "success": false } });
        assert!(check_complete("buildtimes", &result).is_err());
    }
}
