# Nerdtime — Business Plan

**Product:** Open-source time tracking for ADHD terminal nerds (Rust: CLI + TUI + web companion)
**Model:** Everything free when self-hosted · paid hosted version · patron tier
**Status:** Pre-launch (code written, site is "Coming Soon")
**Date:** July 30, 2026
**Prepared from:** Live market research (July 2026) — market sizing, competitor pricing, ADHD community evidence, terminal-tool landscape. Key sources cited inline.

---

## 1. Executive Summary

Nerdtime is an open-source time tracker built for a specific, underserved person: **a developer with ADHD who lives in the terminal.** Time tracking fails these users in predictable ways — they forget to start/stop, they're overwhelmed by "bloaty" SaaS tools, and they abandon anything that adds friction or guilt. The terminal is not a compromise for them; it's a coping mechanism (fewer distractions, no sensory overload, plain text they can trust).

**The insight:** no existing tool combines the three things this audience needs — zero-friction terminal capture (TimeWarrior's power), automatic/forgiving tracking (WakaTime's automation), and ADHD-native design (Sunsama's empathy). That intersection is empty.

**The model:** everything is open source. Users who self-host get **every feature, forever, for $0**. Users who pay (~$5/mo) get the hosted version: zero-setup encrypted sync, backups, push nags, and a web dashboard — convenience, not captivity. A $3/mo patron tier (GitHub Sponsors) captures the generous self-hosters. The public commitment: **we will never add a hosted-only feature.**

**The market:** time tracking software is $3.8–6.1B (2025) growing ~13–15% CAGR. Nerdtime targets a small, hyper-engaged niche within it (terminal-first developers and ADHD users) worth an estimated $60–150M in hosted-service potential — with realistic solo-founders revenue of **$30–50K/year by year 3** via organic, community-driven growth at near-zero customer acquisition cost.

**The ask:** none. This is a bootstrapped solo project. The business goal is a sustainable, self-funding open-source product that pays for itself and eventually the founder's time.

---

## 2. Product & Vision

**Vision:** A time tracker that forgives you — so people with unreliable memories can finally see where their time actually goes.

**Form (all surfaces, Rust):**
- **CLI** — `nt start`, `nt stop`, `nt report` — one-key capture, faster than forgetting
- **TUI** — ratatui-grade, beautiful enough for r/unixporn, live count-up/count-down
- **Web companion** — terminal-aesthetic dashboard: time-blocks, ADHD insights, time-blindness reports

**Platform scope: Linux + macOS only. No Windows.**
- The entire target community (r/commandline, r/unixporn, r/selfhosted, HN terminal threads) is Unix-first. Windows users in this niche are rare — and the ones who exist mostly run WSL2, which can run the Linux binary ("works, but unsupported").
- Smaller support surface for a solo founder; shell-prompt integration (starship/p10k, zsh/bash/fish) is Unix-native; fewer platform-specific bugs (timers, notifications, filesystem).
- Demographic split works in our favor: **Linux = the OSS community heart** (free distribution, credibility), **macOS = the premium-dev demographic** (highest willingness to pay — the natural hosted-subscriber base).
- Distribution — **four channels, launch order:**
  1. **`cargo install nerdtime`** — live the day crates.io is published; zero infra; the dev-native path (works on both platforms)
  2. **GitHub Releases + install script** — `curl -sSL https://nerdtime.dev/install.sh | sh`; ships prebuilt binaries (linux x86_64/aarch64, macos x86_64/aarch64) with SHA256SUMS; script must pin to the latest release and verify checksums
  3. **Homebrew** — personal tap first (`brew tap nerdtime/tap && brew install nerdtime`) for instant control; a Homebrew **core** PR comes later, once there's traction to justify the review queue (core = discoverability + auto-bottling for macOS)
  4. **AUR** — Arch is peak terminal-nerd territory (the audience is literally there); PKGBUILD can build from source via cargo or use the prebuilt release; maintain it yourself or hand to a trusted community maintainer (AUR is community-maintained by nature)
  - Maintenance rule: every release bumps all four channels in lockstep — script checksum, crates.io, tap, PKGBUILD. Automate it or it rots.
  - Windows/WSL2: best-effort, community-supported only — explicitly out of scope.
- Revisit only if Windows demand ever exceeds ~10% of users (unlikely — and Rust keeps the door open if it ever happens).

**Design principles (each backed by community evidence from research):**
1. **Zero friction** — capture must be faster than forgetting ("friction is the #1 killer" — HN)
2. **Forgiving by default** — backfill anything, idle detection for "forgot to stop", no guilt
3. **Ever-present** — shell-prompt live timer, status bar, nudge engine ("out of sight = out of mind")
4. **Time made visible** — count-up + count-down, day-canvas blocks (time blindness)
5. **Local-first, private** — SQLite/JSON, CSV export, full data ownership (privacy is a selling point)
6. **Terminal-native aesthetic** — the product *is* the brand

**The promise (public, non-negotiable):** *we will never add a hosted-only feature. everything ships to self-host. you pay for convenience, not captivity.*

---

## 3. Problem

### 3.1 The ADHD time-management failure cycle
Research across r/ADHD, r/ADHD_Programmers, and Hacker News shows a consistent pattern:

1. **Time blindness** — "by EOD I have no idea how much time I've spent"
2. **Forgetting start/stop** — "I'll remember to write down my starting time but forget to write when I stopped"
3. **Hyperfocus distortion** — days vanish into one problem
4. **App fatigue** — "I've literally tried hundreds of apps. Most ADHDers prefer pen and paper"
5. **Novelty burnout** — "obsessed with tracking everything, then burnt out after a few days" (300-comment thread)
6. **Billing anxiety** — "filling in my own hours is so anxiety inducing"

### 3.2 Why existing tools fail this audience
- **General SaaS (Toggl, Clockify, Harvest):** "overkill and too bloaty"; built for timesheet bureaucracy, not for brains that forget to log. Community verdict: "I've tried using Toggl but it hasn't really stuck."
- **Terminal tools (TimeWarrior, Watson):** powerful but *cold* — no nags, no idle detection, no GUI affordances, no modern TUI (the only TUI front-end has 2 GitHub stars). Users hand-roll bash+zenity nag scripts because nothing ships them.
- **ADHD apps (Sunsama, Tiimo, Forest):** GUI/phone-only, subscription-heavy ($8–25/mo), planner-focused rather than tracker-focused.

**The evidence gap:** "As a fellow ADHDr, I lose track of the entire task tracking system if it doesn't remind me of its existence." Nobody has productized that. Meanwhile, ADHD developers **actively embrace the terminal** as a distraction-reducing environment ("I'm honestly starting to prefer the pure Linux CLI… barely any immediate distractions") — yet no ADHD-native terminal tracker exists.

---

## 4. Solution

Nerdtime delivers the ADHD affordances that make tracking *survive*:

| Capability | What it does | Evidence basis |
|---|---|---|
| One-key capture | Global hotkey / `nt start` | "friction is the key to making this work" (HN) |
| Forgiveness engine | Backfill, idle detection, "forgot to stop" recovery, sleep-safe timers | Explicit HN requests; TimeWarrior fans praise easy error-correction |
| Nudge engine | Optional "what are you doing?" activity sampling | Hand-rolled zenity pattern, productized; Daily's proven check-in design |
| Presence layer | Shell-prompt module (starship/p10k), TUI live view, status bar | r/unixporn appetite; "keep the system in your face" |
| Visible time | Count-up/count-down, day canvas, time-blindness reports | r/ADHD's #1 recurring request (visual timers) |
| Local-first data | SQLite/JSON, CSV, git-syncable | HN Time Cop: "offline only… such a breath of fresh air" |
| Auto-capture (optional) | Editor/IDE + app-window watchdog, local-only by default | WakaTime's proven model, without cloud lock-in |
| Body-doubling (v2) | Lightweight accountability/shared sessions | Focusmate's $8/mo success; core ADHD hack |

**Anti-features (deliberate):** no AI auto-categorization gimmicks, no timesheet/payroll bureaucracy, no cloud-only storage, no guilt-inducing streaks.

---

## 5. Market Analysis

### 5.1 Market size
- **Time tracking software:** $3.8–6.1B (2025), ~13–15% CAGR → $7.9–11.4B by 2030 (Mordor Intelligence: $6.1B → $11.43B @ 13.38%; TBRC: $3.9B → $7.89B @ 14.6%; Fact.MR: $3.8B @ 15.5%). Fragmented market; cloud ≈ 78% of revenue; SMEs ≈ 63%.
- **ADHD software:** consumer ADHD productivity apps monetize successfully (Tiimo: iPhone App of the Year 2025, 3M+ downloads; Forest: 60M users; Sunsama: $17–22/mo). ADHD prevalence ~5–7% of adults, rising post-2020 telehealth boom.
- **Trends in our favor:** privacy/local-first backlash against SaaS (hybrid/private-cloud is the fastest-growing segment, ~16% CAGR); remote-work growth in freelancing; ADHD-dev content is among the highest-engagement topics on HN (732-pt, 633-pt, 456-pt posts).

### 5.2 TAM / SAM / SOM (honest math)

| | Definition | Estimate |
|---|---|---|
| **TAM** | Global time tracking software spend | **$3.8–6.1B (2025)** |
| **SAM** | Terminal-comfortable developers who need time tracking (freelancers, consultants, self-quantifiers, ADHD users). ~30M developers globally; ~1–2.5M plausibly in-niche × $60/yr hosted potential | **$60–150M/yr** |
| **SOM (5-yr)** | 0.1–0.5% of SAM: ~1,000–10,000 users, 200–1,000 paying | **$15K–60K/yr revenue** |

SOM is deliberately conservative: this is a niche product with organic distribution, not a venture-scale business. The numbers that matter are unit economics (below) — this plan is viable at indie scale.

---

## 6. Competitive Landscape & Positioning

| Ring | Players | Weakness nerdtime exploits |
|---|---|---|
| **General SaaS** | Toggl ($9–18/mo), Clockify ($4–12/mo), Harvest ($9–14/mo), RescueTime ($7–12/mo) | "Bloaty", billing-focused, cloud-only, zero ADHD empathy |
| **Terminal/OSS** | TimeWarrior (1.6k★, free), Watson (2.5k★, free), ActivityWatch (18k★, free, auto-only), WakaTime ($99–264/yr) | Cold UX, no nags, no modern TUI, editor/web-locked, weak sync |
| **ADHD apps** | Sunsama ($17–22/mo), Motion (~$19–34/mo), Tiimo (~$10/mo), Forest, Focusmate ($8–12/mo), Goblin Tools (PWYW) | GUI/phone-only, planner-first, subscription-heavy, no terminal |
| **Dead/DIY** | timentask, tt (defunct); countless "I built my own sqlite tracker" HN posts | Every DIY post is a missed customer |

**Positioning statement:**
> *"Time Cop meets TimeWarrior meets WakaTime — it lives in your terminal and nags you like a good friend."*

**Moat:** not code (it's OSS) — the moat is **community trust + the promise**. The "never a hosted-only feature" commitment, the ADHD-native design, and a genuinely beautiful TUI create brand gravity that closed competitors can't copy. r/selfhosted, r/commandline, and r/unixporn become a self-reinforcing distribution engine.

---

## 7. Target Personas

**P1 — The ADHD developer (primary, 60% of audience)**
- Backend/infra/fullstack dev, 25–45, lives in the terminal
- Diagnosed or self-identifies as ADHD; has tried Toggl/Clockify/Forest and abandoned all
- Wants: to see where time goes, to stop feeling guilty about it, zero setup
- Willing to pay: $4–6/mo if it genuinely works; will evangelize if it does

**P2 — The privacy-first self-hoster (30%)**
- r/selfhosted regular; runs everything themselves; allergic to cloud SaaS
- Wants: full features, local data, AGPL assurance, no telemetry
- Willing to pay: $0 for self-host, but $3/mo patron + loud advocacy
- **Value: distribution and credibility out of proportion to revenue**

**P3 — The ADHD freelancer/consultant (10%, highest willingness to pay)**
- Bills by the hour, hates filling timesheets, has time blindness
- Currently paying Harvest/Toggl and hating them
- Willing to pay: $5–10/mo, later a team/agency tier
- **Value: the natural premium segment; billing reports = killer feature**

---

## 8. Business Model & Pricing

### 8.1 Model: Open source everything · sell the hosted convenience
Validated precedents: WakaTime (free local, paid cloud — ~$10K MRR indie hit), Kimai (free self-host, sells Kimai Cloud), Goblin Tools (PWYW sustains an ADHD tool), Plausible (open analytics, paid hosted).

### 8.2 Pricing structure

| Tier | Price | What you get |
|---|---|---|
| **Self-host** | **$0 forever** | Every feature. CLI + TUI + backend + dashboard + insights. AGPL-3.0. |
| **Hosted** | **$5/mo · $49/yr** (30-day trial, no card) | Zero-setup encrypted sync, automatic backups, push nags from anywhere, web dashboard, uptime. Everything in self-host, too. |
| **Patron** | **$3/mo** (GitHub Sponsors) | Supporter badge in the TUI, beta access, name in THANKS.md. For self-hosters who want to fund development. |

### 8.3 Revenue streams (priority order)
1. **Hosting subscriptions** — primary, recurring, pays the infra bill
2. **Patronage** — secondary, captures self-hosters, funds development time
3. **Future (year 2+, never retro-gated):** team/agency tier for ADHD freelancers ($8–10/user/mo), body-doubling/accountability sessions, mobile companion

### 8.4 Unit economics

| Metric | Value | Basis |
|---|---|---|
| Blended revenue per paying user | ~$4.50/mo | $5/mo monthly + $49/yr annual mix |
| CAC | **~$0** | Fully organic (HN, Reddit, OSS community) |
| Gross margin | ~90%+ | Infra is a few dollars/user/month |
| Monthly churn | 8–15% (assumed) | ADHD novelty burnout is documented; annual plans + forgiveness design fight it |
| Avg customer lifetime | 7–12 months | At 8–15% churn |
| LTV (hosted only) | $32–55 | Revenue per user × lifetime; **LTV/CAC effectively infinite** (zero CAC) |
| Break-even on infra | **~20–25 hosted subscribers** | Covers ~$100–120/mo infra at solo scale |

**The churn reality:** this audience churns structurally. The business model is designed around it — low price, annual option, free tier that keeps users in the ecosystem, no guilt in the product. Retention is a *design* problem here (forgiveness, presence), and the plan's KPI section treats D30 retention as the #1 health metric.

---

## 9. Go-To-Market Strategy

### 9.1 Launch sequence (free, high-fit channels — all proven by comparable launches)
1. **Pre-launch (now):** email-capture on nerdtime.dev; public GitHub repo with the "deal" in the README; start building in public immediately
2. **Launch week — Hacker News "Show HN":** Show HNs for comparable tools drew 50–250+ comments; ADHD-adjacent Show HNs hit 329 pts. The TUI screenshot *is* the post.
3. **Same week — r/commandline + r/unixporn:** tracker-in-statusbar aesthetics reliably upvote (217-pt posts); the modern TUI is the hook
4. **Week 2 — r/selfhosted:** recurring "free selfhosted alternative to toggl?" threads every few months — the AGPL server + the promise is the answer to a standing question
5. **Week 2–4 — r/ADHD_Programmers + r/ADHD:** "I built this for my own time blindness" is the proven format (Daily's creator used it); every unanswered "is there an ADHD time tracker?" thread is a lead

### 9.2 Build in public (the compounding channel)
- Devlog series: *"Building a time tracker for my ADHD brain"* — ADHD-dev content is among the most viral topics on HN; Rust + TUI + ADHD is a triple-engagement stack
- Share weekly: TUI progress, retention experiments, churn numbers (honesty builds trust)
- GitHub Sponsors live from day one

### 9.3 Ongoing channels
- Product Hunt (post-launch polish moment), Indie Hackers
- OSS contributor growth (good first issues; the community *is* the sales team)
- Content: "time blindness explained for developers", TUI setup guides for starship/p10k
- Later: "terminal week" themed launches, ADHD newsletter cross-promos (Tiimo/ADHD-focused newsletters)

---

## 10. Roadmap & Milestones

| Phase | Timeline | What ships | Business milestone |
|---|---|---|---|
| **0 — Pre-launch** | M0–1 | Repo public, README + the deal, waitlist live, build-in-public starts | 200+ waitlist emails |
| **1 — Alpha launch** | M2–3 | v0.1 CLI + TUI, local SQLite, pomodoro hooks; Show HN + Reddit launches | 500★, 500 users, 100+ HN/Reddit comments |
| **2 — Stickiness** | M4–6 | Shell-prompt module, idle detection, forgiveness engine, nudge engine, CSV/export | D30 retention > 30%, 1,000 users |
| **3 — Monetization** | M6–9 | AGPL server public, hosted beta, web dashboard v1, patron tier live | First 25 hosted subs (break-even) |
| **4 — 1.0 GA** | M9–12 | v1.0: ADHD insights, time-blindness reports, push nags, hosted GA at $5/mo | 30–80 subs, $150–400 MRR |
| **5 — Expansion** | Y2 | Team/agency tier, body-doubling features, mobile companion, self-host paid support tier | 200 subs, $1.2K MRR |
| **6 — Sustainability** | Y3 | Decision point: full-time indie or steady side project | 300–800 subs, $2–4K MRR |

---

## 11. Financial Projections

### 11.1 Scenarios (3-year, honest ranges)

| | Year 1 | Year 2 | Year 3 |
|---|---|---|---|
| **Conservative** | 25 subs · $150 MRR · $1.5K rev | 80 subs · $450 MRR · $5K rev | 150 subs · $850 MRR · $10K rev |
| **Base** | 50 subs · $300 MRR · $3K rev | 200 subs · $1.1K MRR · $13K rev | 400 subs · $2.2K MRR · $26K rev |
| **Optimistic** | 80 subs · $500 MRR · $5K rev | 350 subs · $1.9K MRR · $22K rev | 700 subs · $3.8K MRR · $45K rev |

*Base-case assumptions: 2–4% free→paid conversion, 8–15% monthly churn, $0 CAC, patrons add +30% to subscription revenue. Benchmarks: WakaTime took years to reach ~$10K MRR; Time Cop is small but profitable; Goblin Tools sustains via PWYW. These numbers are consistent with comparable indie launches — deliberately not hockey sticks.*

### 11.2 Costs (solo founder)

| Item | Monthly | Notes |
|---|---|---|
| Hosting (VPS + Postgres + storage) | $20 → $100–200 | Scales with paid users only; self-hosters cost $0 |
| Domain, email, DNS, analytics | ~$10 | |
| Tools (GitHub Sponsors fees, etc.) | ~5% of revenue | |
| **Total fixed** | **~$30–50/mo** | Break-even ≈ 20–25 hosted subs |
| Founder time | 10–20 hrs/wk (side) → full-time at Y3 decision | The real investment |

### 11.3 Profitability
- **Year 1:** modest loss / break-even (~$1–3K net) — acceptable; the asset built is community + brand
- **Year 2:** profitable ($8–15K net)
- **Year 3:** $20–40K net — sustainable indie income; decision point on full-time

---

## 12. Operations & Open-Source Governance

- **Licensing:** MIT client · **AGPL-3.0 server** (self-hostable by anyone; closed resellers blocked; commercial hosting stays ours)
- **The promise as governance:** "no hosted-only features" written into the README and docs — a public, auditable commitment; the community polices it (that's the point)
- **Repo structure:** `nerdtime` (client) + `nerdtime-server` (backend); clean API boundary (sync + dashboard endpoints); client never *requires* the server
- **Community:** CONTRIBUTING + good-first-issues; security policy; opt-in, count-only telemetry (privacy is the brand — never violate it)
- **Support economics:** self-hosters get docs + community-first support; hosted subscribers get email support; a paid "self-host support" tier is a Year-2 option
- **Sustainability:** the tool must never die silently — if the founder ever stops, the AGPL server means the community can run it forever (this is also a retention feature)

---

## 13. Risks & Mitigations

| Risk | Severity | Mitigation |
|---|---|---|
| **Monetization ceiling** — CLI users resist subscriptions; hosted-only value is "just ops" | High | Convenience pricing ($5/mo no-brainer), patron tier, team tier later; sell the dashboard + insights, not the binary |
| **Retention churn** — ADHD novelty burnout ("obsessed for 3 days, then abandon") | High | Forgiveness design, zero-guilt UX, presence (nags/prompt), annual plans, free tier keeps users in ecosystem; D30 retention is the #1 KPI |
| **Niche is genuinely small** | Medium | Niche is small but free-to-reach and hyper-loyal; adjacent expansion: freelancer billing, selfhosted community, students |
| **Support burden from self-hosters** | Medium | Docs-first, community support, templates (docker-compose), paid support tier later |
| **Incumbent gravity** (Tiimo's Apple award, Forest 60M users) | Medium | Never head-on; the CLI identity + the promise are the only defensible wedges; win the dev/selfhosted community as a moat |
| **Manual tracking unreliability** | Medium | Auto-capture, idle detection, forgiveness engine are core, not extras |
| **Name/trademark collisions** ("NerdTime") | Low–Med | Verify GitHub/npm/crates/trademark/App Store before brand investment |
| **Hosted backend security** | Low–Med | Encrypted sync, backups with restore drills, security policy, no telemetry |
| **Founder burnout** (solo, community pressure, ADHD-adjacent audience) | Medium | Scope discipline (roadmap is small), build-in-public honesty, community contributions; the business plan explicitly budgets hobby-grade pace |

---

## 14. KPIs (what we watch monthly)

| Metric | M3 | M12 | M24 |
|---|---|---|---|
| GitHub stars | 500 | 2,000 | 5,000 |
| Weekly active users (opt-in count) | 200 | 1,200 | 4,000 |
| **D30 retention** (health metric) | >25% | **>30%** | >35% |
| Hosted subscribers | 5 | 50 | 200 |
| Patrons | 10 | 40 | 120 |
| MRR | $30 | $300 | $1,200 |
| Paid churn (monthly) | <15% | <10% | <8% |
| Self-host instances (downloads) | 300 | 2,000 | 7,000 |

---

## 15. Strategic Options (long-term)

1. **Indie lifestyle business (base case):** $30–50K/yr, full-time solo by Y3, community-owned OSS. 
2. **Freelancer/agency expansion (natural next step):** ADHD freelancers already pay Harvest/Toggl and hate them; a billing-reports tier at $8–10/user/mo is the most plausible growth vector.
3. **Acquisition (unlikely, don't plan on it):** dev-tool companies occasionally acquire beloved niche OSS; the community + brand would be the asset.
4. **Community succession (worst case, graceful):** AGPL means the project outlives the business; a maintainer handoff keeps the promise intact.

**North star:** *a time tracker people with ADHD actually keep using* — measured by D30 retention and self-hosted longevity, not by revenue maximization. Revenue exists to sustain the tool; the tool exists to forgive.

---

## Appendix: Key Evidence Threads

- HN "How Not to Do Time Tracking" (130 cmts) — friction as #1 killer — news.ycombinator.com/item?id=19199719
- HN klog Show HN — "lack of friction is the key" — news.ycombinator.com/item?id=25995838
- HN Taskwarrior/ADHD — hand-rolled zenity nags, sleep-safe timers — news.ycombinator.com/item?id=41372726
- HN Time Cop — offline/privacy demand — news.ycombinator.com/item?id=22748242
- r/selfhosted "selfhosted alternative to toggl?" — reddit.com/r/selfhosted/comments/um5ck7
- r/ADHD "Time Tracking app specifically for ADHD?" — reddit.com/r/ADHD/comments/1e0mn8p
- r/ADHD tracking→burnout (300 cmts) — reddit.com/r/ADHD/comments/mfe3ce
- r/ADHD_Programmers "I need help with time tracking!" — reddit.com/r/ADHD_Programmers/comments/1kk090r
- Market size: Mordor Intelligence, TBRC, Fact.MR (2025 reports); pricing verified live from vendor pages July 2026
