<a href="https://rari.build" target="_blank">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/rari-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/rari-light.svg">
    <img alt="rari" src=".github/assets/rari-light.svg" width="200">
  </picture>
</a>

> Runtime Accelerated Rendering Infrastructure

[![npm version](https://img.shields.io/npm/v/rari.svg)](https://www.npmjs.com/package/rari)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Discord](https://img.shields.io/badge/chat-discord-blue?style=flat&logo=discord)](https://discord.gg/GSh2Ak3b8Q)

# rari vs Next.js Benchmark Suite

This benchmark suite provides a comprehensive comparison between **rari** (Rust-powered React Server Components) and **Next.js**.

## Benchmark Objectives

### Performance Metrics

- **Server-side rendering speed** - Time to render all components on server
- **Time to First Byte (TTFB)** - Server response latency (P50, P95, P99)
- **Streaming delivery** - Progressive Suspense chunks on `/stream`
- **Bundle size comparison** - Client-side JavaScript payload
- **Build times** - Production build speeds
- **Concurrent request handling** - Throughput under load (requests/sec)
- **Memory usage** - Runtime memory consumption under load

### What's Being Tested

The benchmark suite tests:

- **Homepage (`/`)** — 8 Server Components rendered statically (Counter, TestComponent, ShoppingList, WhatsHot, EnvTestComponent, FetchExample, ServerWithClient, Markdown)
- **Streaming (`/stream`)** — 10 Suspense boundaries with clustered delays for progressive RSC delivery

## Quick Start

### Prerequisites

- Node.js 22+
- pnpm (install with `corepack enable`)
- Rust and Cargo
- **just** - Command runner (install with `cargo install just`)

### Setup

```bash
# One-command setup (installs all dependencies and tools)
just setup

# Or complete initialization (setup + build + compile)
just init
```

### Run Benchmarks

```bash
# Build both apps for production
just build

# Run complete benchmark suite
just benchmark-all

# Run specific benchmarks
just buildtest
just benchmark
just loadtest
just streamtest

# Quick tests with oha
just quick-test-rari
just quick-test-nextjs
```

## Test Scenarios

### 1. Performance Benchmark

Tests server-side rendering performance with sequential requests:

- **Warmup phase** - 50 requests to warm up the server
- **Test phase** - 20 measured requests
- **Metrics collected** - Min, max, avg, P50, P95, P99 response times, response size, error rate

### 2. Streaming Suspense Benchmark

Standalone test for progressive RSC streaming on `/stream` (inspired by [rari-vs-nextjs](https://github.com/jarick/rari-vs-nextjs)):

- **Route** - 10 `<Suspense>` boundaries with delays 100ms×5, 500ms×3, 1000ms×2
- **rari** - `loading.tsx` enables streaming mode
- **Next.js** - `force-dynamic` + Suspense
- **Per-chunk profile** - TTFB, first resolved card, last byte, inter-chunk gaps, progressive resolved cards
- **Throughput** - lighter load via `oha` (25 connections, 15s) because Suspense adds async backpressure
- **Primary metrics** - TTFB, first content, and throughput (last-byte is dominated by the 1000ms cards)
- **Notes** - Requests use `Accept-Encoding: identity` so compression doesn't merge flushes; "HTTP frames" are client-observed body frames, not React Suspense boundaries

```bash
# Full streaming benchmark (profile + throughput)
just streamtest

# Chunk timing only
just streamtest-profile
```

### 3. Load Test

Tests concurrent request handling using `oha`:

- **Duration** - 30 seconds (configurable)
- **Concurrent connections** - 50 (configurable)
- **Metrics collected** - Throughput (req/sec), latency percentiles, error rates, timeouts

### 4. Build Time Test

Compares production build performance:

- **Build command** - `pnpm run build` for both frameworks
- **Metrics collected** - Build duration, bundle size, chunk count, warnings, errors

## Metrics Collection

### Performance Benchmark Metrics

- **Response times** - Min, max, avg, P50, P95, P99 (in milliseconds)
- **Response size** - Average payload size in bytes
- **Success rate** - Percentage of successful requests
- **Error count** - Number of failed requests

### Streaming Benchmark Metrics

- **TTFB** - Time to first byte / first chunk
- **First content** - When the first resolved Suspense card marker (`data-bench-stream="resolved"`) appears
- **Resolved cards** - Count of resolved cards in the response (expected: 10)
- **Progressive resolved** - Cards resolved by 500ms / 1s / 2s / 5s
- **Last byte** - Time to complete the streamed response (delay-dominated)
- **HTTP frames** - Client-observed body frames (not Suspense boundaries)
- **Inter-chunk gaps** - mean / p50 / p95 / max between frames
- **Throughput** - req/s under light concurrent load on `/stream`

### Load Test Metrics

- **Throughput** - Requests per second (avg, min, max)
- **Latency** - Response time percentiles (P50, P90, P95, P99) in milliseconds
- **Errors** - Failed requests and timeouts
- **Duration** - Total test duration

### Build Metrics

- **Build time** - Total production build duration
- **Bundle size** - Total size of client-side JavaScript and CSS
- **Chunk count** - Number of generated files
- **Warnings/Errors** - Build output analysis

## Configuration

Both applications are configured to be as equivalent as possible:

### Shared Features

- App Router with file-based routing
- Homepage route (`/`) with 8 server components
- Streaming route (`/stream`) with identical Suspense trees
- Server components by default
- TypeScript throughout
- Tailwind CSS for styling
- Identical component implementations

### rari App

- Rust-powered React Server Components runtime
- Vite-based build system
- Production server on port 3000

### Next.js App

- Node.js-based React framework
- Turbopack build system
- Production server on port 3001

## Actual Results

Based on the benchmark run from January 1, 2027, with rari v0.19.1 and Next.js v16.5.3. It ran on a 16-core AMD EPYC Linux machine from Namespace, and the numbers are medians of 8 runs.

Each framework runs as one server process with its default settings. rari uses every core from that process, while `next start` runs JavaScript on a single thread, so the throughput gap grows with the number of cores.

### Build Performance

| Metric        | rari                | Next.js             | Improvement   |
| ------------- | ------------------- | ------------------- | ------------- |
| Build Time    | 0.93s               | 2.78s               | 66.4% faster  |
| Client Bundle | 342.58 KB (9 files) | 580.00 KB (8 files) | 40.9% smaller |

### Performance Benchmark

| Metric                | rari         | Next.js      | Improvement  |
| --------------------- | ------------ | ------------ | ------------ |
| Average Response Time | 0.16ms       | 1.54ms       | 89.3% faster |
| P95 Latency           | 0.17ms       | 1.69ms       | 90.0% faster |
| Response Size         | 52,918 bytes | 37,454 bytes | 41.3% larger |

### Load Test Performance (30s duration, 50 concurrent connections)

| Metric          | rari               | Next.js          | Improvement       |
| --------------- | ------------------ | ---------------- | ----------------- |
| Throughput      | 177,111.58 req/sec | 1,768.19 req/sec | 9,916.5% higher   |
| Average Latency | 0.28ms             | 28.29ms          | 99.0% faster      |
| P95 Latency     | 0.63ms             | 35.52ms          | 98.2% faster      |
| Total Requests  | 5,314,278          | 53,050           | 9,917.5% more     |
| Errors          | 0                  | 0                | 100% success rate |
| Timeouts        | 0                  | 0                | 100% success rate |

### Streaming Suspense (`/stream`)

| Metric              | rari        | Next.js     | Ratio |
| ------------------- | ----------- | ----------- | ----- |
| TTFB                | 0.45ms      | 2.85ms      | 6.28x |
| First content       | 102ms       | 102ms       | 1.00x |
| Last byte           | 1004ms      | 1003ms      | 1.00x |
| Resolved cards      | 10          | 10          | —     |
| HTTP frames         | 10          | 10          | —     |
| Gap p95             | 499ms       | 500ms       | 1.00x |
| Resolved @500ms     | 5           | 5           | —     |
| Resolved @1000ms    | 8           | 8           | —     |
| Throughput (15s/25) | 25.00 req/s | 25.00 req/s | 1.00x |

## Running Individual Tests

### Starting Servers

```bash
# Start Rari production server (port 3000)
just start-rari

# Start Next.js production server (port 3001)
just start-nextjs

# Check if servers are running
just check-servers
```

### Performance Testing

```bash
# Run performance benchmark (requires servers to be running)
just benchmark
```

### Load Testing

```bash
# Run load test (requires servers to be running)
just loadtest

# Quick load tests with custom parameters
just quick-test-rari 30s 100
just quick-test-nextjs 30s 100
```

### Streaming Testing

```bash
# Per-chunk profile + throughput on /stream
just streamtest

# Profile only (no oha)
just streamtest-profile
```

### Build Time Testing

```bash
# Run build time comparison
just buildtest
```

### Repeated Runs

```bash
# Build both apps, run everything 4 times and save the medians
just benchmark-runs

# Choose the number of runs
just benchmark-runs 6
```

This starts and stops both servers for you, so stop any that are already running. Half the runs test Next.js first. The saved results include the hardware and versions they came from.

### Running on Namespace

The **Benchmarks** workflow does the same on a 16-core [Namespace](https://namespace.so) runner. Start it from the Actions tab, or with:

```bash
gh workflow run benchmarks.yml -f rari-version=0.19.1
```

When it finishes, the run's summary shows the results and links to a branch you can open as a pull request. Nothing reaches `main` until you merge it.

Only compare results from the same kind of machine. Results from before 2027 don't say which machine they came from.

### Viewing Results

```bash
# View latest results
just results

# View specific result types
just results-build
just results-perf
just results-load
just results-stream
```

### Development Commands

```bash
# Clean build artifacts
just clean

# Clean and rebuild
just rebuild

# Format, check, and lint
just fmt
just check
just lint

# Compile benchmark tools
just compile
```

## Available Commands

Run `just` to see all available commands, or `just --list` for a detailed list.

### Common Workflows

**First-time setup:**

```bash
just init
```

**Running benchmarks:**

```bash
# 1. Build the apps
just build

# 2. Start servers (in separate terminals)
just start-rari
just start-nextjs

# 3. Run benchmarks
just benchmark-all
```

**Quick iteration:**

```bash
just rebuild
just buildtest
just check-servers
```

## Contributing

When adding new benchmark scenarios:

1. **Ensure parity** - Both apps should have equivalent functionality
2. **Update both apps** - Add components/routes to both rari and nextjs
3. **Update benchmark tools** - Modify the Rust benchmark tools in `tools/benchmark/src/`
4. **Document changes** - Update this README with new test scenarios
5. **Run all tests** - Verify with `just benchmark-all`

## License

MIT License - see [LICENSE](LICENSE) for details.
