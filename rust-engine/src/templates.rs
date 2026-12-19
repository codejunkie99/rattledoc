//! 8 Commercial Production-Grade Templates shipped inside the single RattleDoc binary.

pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub badge: &'static str,
    pub content: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "pitch-deck",
        name: "Series A Pitch Deck",
        category: "Deck",
        badge: "6 slides | 16:9",
        content: r#"---
mode: deck
page: 16x9
theme: ocean
title: Vertex AI Infrastructure — Series A
footer: Vertex Systems Inc. | Confidential | Slide {page} of {pages}
---

:::cover
badge: SERIES A | $12M RAISE
title: Zero-Latency Document Infrastructure for AI Agents
subtitle: Replacing 480 MB headless browsers with a 1 MB formally verified layout engine
meta: Maya Patel, CEO | maya@vertex.dev | December 2026
:::

===

# Traction & Unit Economics

:::kpi
Annualized ARR | $2.4M | +312% YoY | up
API Renders / Mo | 48.2M | 99.99% SLA | up
Gross Margin | 94.2% | 80x lower compute | up
Net Dollar Retention | 146% | Zero enterprise churn | up
:::

:::callout success
title: Why Founders Switch in One Afternoon
Replacing Playwright/Chromium render farms cuts cloud PDF compute costs by 96% and eliminates cold-start timeouts across autonomous agent workflows.
:::

===

# Problem vs. Breakthrough

:::columns 2
## Legacy Browser Rendering
- Headless Chrome consumes **350–500 MB** RAM per worker
- Cold start takes **950–1,500 ms** per invoice or slide deck
- Unverified C++ browser engine exposes SSRF and crash surface
- Brittle HTML/CSS pagination breaks tables and page headers
:::col
## The RattleDoc Engine
- Single **1 MB** native binary with **zero external runtime**
- Sub-**5 ms** vector PDF 1.4 and compressed PNG slide export
- **86 machine-checked AnTT theorems** proving zero buffer crashes
- Deterministic integer layout with exact Adobe Standard 14 metrics
:::

===

# Quarterly Revenue Trajectory

:::chart bar
title: Annualized Recurring Revenue ($k USD)
unit: k
Q1 25 | 380 | #94A3B8
Q2 25 | 690 | #64748B
Q3 25 | 1120 | #38BDF8
Q4 25 | 1640 | #0284C7
Q1 26 | 2400 | #059669
:::

===

# Built for Autonomous AI Agents

:::columns 2
## One API Call, Crisp Output
1. Agents emit clean `.rdoc` markup — zero HTML escaping bugs
2. Deterministic layout guarantees zero text overlap or clipping
3. Stream vector PDF or ZIP slide decks straight to customers
:::col
```bash
curl -X POST https://api.rattledoc.dev/v1/render/pdf \
  -H "Authorization: Bearer rdoc_live_99a4" \
  -H "Content-Type: application/json" \
  -d '{"template":"invoice","rdoc":"..."}' \
  --output invoice.pdf
```
:::

===

# Pricing Tiers & Use of Funds

:::table
align: l,r,r,l
Tier | Price | Included Renders | Target Customer
Starter Desktop | $39 once | Unlimited local | Solo founders & consultants
Pro API | $49 / mo | 50,000 renders | Indie SaaS & AI agent teams
Scale | $249 / mo | 500,000 renders | High-volume FinTech & B2B
Enterprise | Custom | On-prem ELF + SLA | Regulated financial institutions
:::

:::callout info
title: The Ask — $12M Series A
60% Systems & Formal Verification Engineering | 25% Developer GTM | 15% Enterprise Security & SOC2.
:::
"#,
    },
    Template {
        id: "invoice",
        name: "Client Invoice",
        category: "Billing",
        badge: "1p | A4",
        content: r#"---
mode: invoice
page: a4
theme: slate
title: INVOICE
footer: Northstar Systems LLC | billing@northstar.dev | Page {page} of {pages}
margin: 48
font_size: 10
---

:::invoice
number: INV-2026-1042
issued: 2026-12-19
due: 2027-01-18
currency: $
terms: Net 30 | ACH / Wire / Card
from: Northstar Systems LLC; 548 Market St, Suite 41200; San Francisco, CA 94104; EIN 84-2910482
to: Meridian FinTech Corp; Attn: Accounts Payable; 200 West Street, Floor 14; New York, NY 10282
:::

:::table
align: l,r,r,r
Description | Qty | Unit Price | Amount
Verified PDF & Slide Engine Enterprise License (Annual) | 1 | $6,000.00 | $6,000.00
Custom Brand Kit & Multi-Currency Invoice Templates | 1 | $1,800.00 | $1,800.00
Dedicated High-Throughput API Cluster Onboarding | 12 hrs | $225.00 | $2,700.00
Priority Slack Engineering Support (Q1 2027) | 1 | $950.00 | $950.00
:::

:::totals
Subtotal | $11,450.00
Volume Discount (5%) | -$572.50
Sales Tax (0% B2B Software) | $0.00
Total Due (USD) | $10,877.50
:::

:::callout info
title: Payment Instructions
Please remit via ACH/Wire to **Silicon Valley Commercial Bank** | Routing `121140399` | Account `8842019442` | Reference `INV-2026-1042`. Questions? Contact billing@northstar.dev.
:::
"#,
    },
    Template {
        id: "board-report",
        name: "Executive Board Report",
        category: "Report",
        badge: "Multi-page | A4",
        content: r#"---
mode: report
page: a4
theme: slate
title: Q4 2026 Executive Board Report
subtitle: Revenue, Infrastructure Efficiency & Product Roadmap
author: Executive Leadership
date: 2026-12-19
header: Q4 2026 Executive Board Report
footer: Board Confidential | Page {page} of {pages}
margin: 48
font_size: 10
---

:::cover
badge: BOARD OF DIRECTORS PACKET
title: Q4 2026 Executive Performance Report
subtitle: Commercial growth, verified engine rollout, and 2027 operating plan
meta: Prepared by Leadership | December 19, 2026
:::

:::kpi
Q4 Net New ARR | $760K | +42% QoQ | up
Active Agent Teams | 1,420 | +68% QoQ | up
P99 Render Latency | 4.8 ms | -99.4% vs Chrome | up
Cash Runway | 31 mos | Cash-flow neutral Q3 | up
:::

# 1. Quarter Highlights

Q4 marked our inflection from early developer adoption to **production enterprise contracts**. Migrating our document rendering fleet from Headless Chrome to the compiled **RattleDoc** engine cut cloud infrastructure spend by **$41,200/month** while pushing P99 latency under `5 ms`.

:::columns 2
## Commercial Wins
- Closed 14 annual enterprise contracts averaging **$38K ACV**
- Launched self-serve Desktop App (`macOS` + `Windows`) with 2,100 paid licenses
- Expanded partner integrations with 4 major AI agent frameworks
:::col
## Engineering & Reliability
- Shipped **86 machine-checked AnTT proofs** covering parser, layout, PDF & PNG
- Zero P0/P1 production incidents across **48.2M** rendered documents
- Reduced slide PNG bandwidth by **96%** via Sub-filtered DEFLATE
:::

:::chart hbar
title: Cold-Start PDF Render Latency by Engine (ms — Lower is Better)
unit: ms
RattleDoc Native (O3) | 2 | #059669
RattleDoc Verified ELF | 5 | #0284C7
ReportLab (Python) | 274 | #64748B
WeasyPrint | 1017 | #D97706
Playwright + Chrome | 1494 | #DC2626
:::

# 2. Department KPI Breakdown

:::table
align: l,l,r,r,r
Department | Key Initiative | Q3 Actual | Q4 Actual | Status
Core Engine | Native macOS/Linux/Win Release | 14.0 ms | 1.8 ms | Exceeded
API Platform | 99.99% Multi-Region SLA | 99.91% | 99.99% | On Track
Enterprise Sales | FinTech & Legal Pilots | 6 logos | 14 logos | Exceeded
Self-Serve Growth | Desktop + Pro API Signups | 480 | 1,420 | Exceeded
Security & Proofs | AnTT Dual-Kernel Suite | 42 proofs | 86 proofs | Complete
:::

:::callout success
title: 2027 Priority
Expand self-serve API distribution, launch collaborative Brand Kits for agencies, and achieve SOC2 Type II certification by Q2 2027.
:::
"#,
    },
    Template {
        id: "proposal",
        name: "Consulting Proposal & SOW",
        category: "Sales",
        badge: "2p | A4",
        content: r#"---
mode: report
page: a4
theme: forest
title: AI Automation Proposal & Statement of Work
header: Consulting Proposal | Prepared for Horizon Logistics
footer: Apex Advisory Studio | Proposal #2026-88 | Page {page} of {pages}
margin: 48
font_size: 10
---

:::cover
badge: CLIENT PROPOSAL & SOW
title: Autonomous Document & Billing Pipeline Modernization
subtitle: Replacing legacy manual reporting with real-time verified PDF & deck generation
meta: Prepared for Horizon Logistics | Valid until January 15, 2027
:::

:::kpi
Project Timeline | 4 Weeks | Fixed milestone delivery | neutral
Projected Savings | $185K/yr | 94% faster invoice cycle | up
Fixed Investment | $24,000 | 50% kickoff / 50% launch | neutral
:::

# Executive Overview

Horizon Logistics currently generates **18,000 monthly shipping invoices and client QBR decks** through fragile spreadsheet exports and slow headless browser scripts. This engagement replaces that entire workflow with a single zero-dependency verified rendering pipeline.

# Deliverables & Milestone Schedule

:::table
align: l,l,r,r
Phase | Deliverables | Duration | Fee
Phase 1: Discovery | Document audit, Brand Kit & `.rdoc` schema | Week 1 | $4,500
Phase 2: Templates | Automated Invoice, BOL & QBR Deck templates | Week 2 | $7,500
Phase 3: API Integration | ERP webhook connector + sub-5 ms PDF API | Week 3 | $7,500
Phase 4: Launch & QA | Load testing, team handoff & 60-day warranty | Week 4 | $4,500
:::

:::callout info
title: Acceptance & Kickoff
Upon written approval, work begins within 3 business days. All source templates, Brand Kit configurations, and deployment scripts transfer 100% to Horizon Logistics upon final payment.
:::
"#,
    },
    Template {
        id: "investor-update",
        name: "Monthly Investor Update",
        category: "Startup",
        badge: "1p | A4",
        content: r#"---
mode: report
page: a4
theme: ocean
title: Investor Update — December 2026
header: Monthly Investor Update | December 2026
footer: Confidential — Investors Only | Page {page} of {pages}
margin: 48
font_size: 10
---

# December 2026 Investor Update

Hi everyone — quick snapshot of an incredible finish to Q4. We crossed **$200K MRR** this week and shipped our standalone macOS/Windows desktop app with zero Docker dependencies.

:::kpi
MRR | $204K | +24% MoM | up
Monthly Burn | $38K | Down $14K MoM | up
Cash Balance | $2.85M | 75 mos runway | up
Paying Teams | 618 | +112 this month | up
:::

:::columns 2
## Top Wins
- Launched **RattleDoc Desktop** (macOS Apple Silicon + Windows) — 340 paid licenses in 72 hours
- Signed our largest annual API contract (**$48K/yr**) with a Fortune 500 insurance broker
- Cut AWS compute bill by **71%** after switching all PDF workers to our static binary
:::col
## Focus & Asks
- **Hiring:** Looking for 1 senior Rust/systems engineer (remote or SF/Bengaluru)
- **Intros:** Warm intros to Heads of AI Platform at B2B FinTech or LegalTech companies
- **Product:** Launching Stripe billing & team Brand Kits on January 8
:::

:::chart bar
title: Monthly Recurring Revenue Growth ($k)
unit: k
Aug | 88 | #94A3B8
Sep | 112 | #64748B
Oct | 138 | #38BDF8
Nov | 164 | #0284C7
Dec | 204 | #059669
:::

Thank you for all the introductions and candid feedback this year — onward to $500K MRR in 2027!
"#,
    },
    Template {
        id: "one-pager",
        name: "Product Sales One-Pager",
        category: "Marketing",
        badge: "1p | Letter",
        content: r#"---
mode: report
page: letter
theme: warm
title: RattleDoc Enterprise One-Pager
footer: RattleDoc | hello@rattledoc.dev | https://rattledoc.dev
margin: 44
font_size: 10
---

:::cover
badge: PRODUCT OVERVIEW
title: Kill Headless Chrome for Agent PDFs & Slide Decks
subtitle: Sub-5 ms vector PDFs & compressed PNG slides from a single 1 MB verified binary
meta: Built in Anthropic's Rattle + Native Rust | Zero Runtime Dependencies
:::

:::kpi
Speedup | 294x | vs Playwright + Chrome | up
Binary Size | 1 MB | vs 483 MB Chromium | up
Memory | 13 MB | vs 144 MB Chrome RSS | up
Formal Proofs | 86 | Zero buffer crashes | up
:::

:::columns 2
## Built for AI Agents & SaaS Teams
- **Zero browser flakiness:** Never debug zombie Chrome processes or OOM crashes again.
- **Agent-native markup:** LLMs generate `.rdoc` cleanly on the first try without broken CSS.
- **Dual output parity:** One pass emits crisp vector PDF 1.4 and 1280x720 PNG slide decks.
:::col
## Enterprise Ready
- **Deploy anywhere:** Native binaries for macOS, Linux, Windows, plus a 1.7 MB `FROM scratch` container.
- **Strict isolation:** Zero network calls, zero libc attacks, deterministic integer math.
- **Brand Kits:** Custom company logos, hex palettes, and repeatable executive templates.
:::

:::table
align: l,r,r,r
Capability | RattleDoc | WeasyPrint | Headless Chrome
Cold-Start Invoice PDF | 2–5 ms | 1,017 ms | 956–1,494 ms
Container / Runtime Size | 1.7 MB | 180+ MB | 480+ MB
Formal Safety Proofs | 86 AnTT Proofs | None | None
:::
"#,
    },
    Template {
        id: "tech-spec",
        name: "Engineering RFC / Tech Spec",
        category: "Engineering",
        badge: "2p | A4",
        content: r#"---
mode: report
page: a4
theme: slate
title: RFC-042: Verified Document Layout Pipeline
header: Engineering RFC-042 | Status: Approved
footer: Platform Architecture | Page {page} of {pages}
margin: 48
font_size: 10
---

# RFC-042: Zero-Dependency Verified Document Pipeline

**Author:** Core Systems Team | **Status:** Approved | **Target:** Production Q1 2027

:::callout info
title: Summary
Migrate all customer-facing PDF invoices, executive reports, and PNG slide previews off Puppeteer onto a single-binary pure-integer layout engine verified in AnTT.
:::

# Architecture & Contracts

All layout geometry operates in unsigned 32-bit **centipoints** (`1 pt = 100 cpt`), eliminating floating-point drift across CPUs and making termination and containment proofs tractable in `AnTT`.

```rust
pub fn render_verified_pdf(input: &[u8]) -> Vec<u8> {
    let doc = parser::parse_document(input);      // O(N), depth <= 2, total
    let dl  = layout::layout_document(&doc);      // x + w <= W, y + h <= H
    pdf::emit_pdf(&dl)                            // monotonic 20-byte xref
}
```

# Rollout & Verification Matrix

:::table
align: l,l,r,l
Stage | Verification Gate | Target Latency | Owner
Stage 1: Shadow Mode | 100k shadow invoices vs qpdf --check | < 5 ms p99 | Core Infra
Stage 2: 10% Canary | Zero visual diffs + PNGCheck 100% | < 5 ms p99 | Billing Team
Stage 3: 100% Cutover | Decommission 24 Chrome render pods | < 5 ms p99 | SRE
:::
"#,
    },
    Template {
        id: "resume",
        name: "Executive Resume / CV",
        category: "Personal",
        badge: "1p | Letter",
        content: r#"---
mode: report
page: letter
theme: slate
title: Aarav Sharma — Principal Systems Engineer
footer: aarav@sharma.dev | github.com/aaravsharma | Bengaluru / Remote
margin: 44
font_size: 10
---

# Aarav Sharma
**Principal Systems Engineer & Formal Verification Lead** | Bengaluru, India | aarav@sharma.dev

---

## Experience

### Principal Systems Engineer — Vertex Infrastructure (2024 – Present)
- Architected a **1 MB zero-dependency PDF & slide rendering engine** in Anthropic's Rattle and Rust, cutting render latency from `1,490 ms` to **`2.1 ms`** across 48M monthly API calls.
- Mechanized **86 machine-checked theorems** in AnTT (`antt-core` verified, zero axioms) covering parser totality, layout containment, and framebuffer memory safety.
- Reduced annual cloud rendering costs by **$490K/yr** by retiring 30+ Chromium worker nodes.

### Staff Software Engineer — Meridian Cloud (2021 – 2024)
- Led a 9-engineer team building high-throughput billing and document automation pipelines handling **$1.4B** in annual B2B invoice volume.
- Designed deterministic fixed-point accounting ledgers and sub-10 ms edge API gateways in Rust.

:::columns 2
## Technical Skills
- **Systems:** Rust, Anthropic Rattle, C++, x86-64 Linux, Bazel
- **Verification:** AnTT, Lean 4, Property-Based Fuzzing
- **Infrastructure:** Docker (`FROM scratch`), Cloud Run, Fly.io
:::col
## Education & Highlights
- **B.Tech Computer Science** — IIT Bombay (First Class with Distinction)
- Speaker at Systems & AI Engineering Summit 2026
- Open-source maintainer of RattleDoc (10K+ downloads)
:::
"#,
    },
];

pub fn find_template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}
