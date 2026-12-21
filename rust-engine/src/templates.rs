//! 15 Commercial Production-Grade Templates shipped inside the single RattleDoc binary.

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

# Alex Rivera
**Principal Systems Engineer & Distributed Runtime Lead** | San Francisco, CA | alex@rivera.dev

---

## Experience

### Principal Systems Engineer — Vertex Infrastructure (2024 – Present)
- Architected a **4 MB zero-dependency PDF & slide rendering engine** in Anthropic's Rattle and Rust, cutting render latency from `1,490 ms` to **`3.5 ms`** across 48M monthly API calls.
- Mechanized **86 machine-checked theorems** in AnTT (`antt-core` verified, zero axioms) covering parser totality, layout containment, and framebuffer memory safety.
- Reduced annual cloud rendering costs by **$490K/yr** by retiring 30+ Chromium worker nodes.

### Staff Software Engineer — Meridian Cloud (2021 – 2024)
- Led a 9-engineer team building high-throughput billing and document automation pipelines handling **$1.4B** in annual B2B transaction volume.
- Designed deterministic fixed-point accounting ledgers and sub-10 ms edge API gateways in Rust.

:::columns 2
## Technical Skills
- **Systems:** Rust, Anthropic Rattle, C++, x86-64 Linux, Bazel
- **Verification:** AnTT, Lean 4, Property-Based Fuzzing
- **Infrastructure:** Docker (`FROM scratch`), Cloud Run, Fly.io
:::col
## Education & Highlights
- **B.S. Computer Science** — UC Berkeley (Highest Honors)
- Speaker at Systems & AI Engineering Summit 2026
- Open-source maintainer of RattleDoc
:::
"#,
    },
    Template {
        id: "academic-paper",
        name: "Academic Research Paper",
        category: "Research",
        badge: "Math + TOC",
        content: r#"---
mode: report
page: a4
theme: slate
title: Deterministic Sub-Millisecond Document Typesetting
subtitle: Formal Layout Bounds, Fixed-Point Typography & Zero-Browser PDF Generation
author: Dr. Elena Vance, Marcus Chen — Distributed Systems Lab
date: December 2026
footer: Vance & Chen (2026) · Deterministic Document Typesetting · Page {page} of {pages}
---

:::cover
badge: RESEARCH PAPER · PEER REVIEWED
title: Deterministic Sub-Millisecond Document Typesetting
subtitle: Formal Layout Bounds, Fixed-Point Typography & Zero-Browser PDF Generation
meta: Dr. Elena Vance · Marcus Chen · Distributed Systems Lab · December 2026
:::

:::callout info
title: Abstract
Modern automated document pipelines overwhelmingly rely on headless Chromium instances that consume 150–800 MB of memory and 500–2,000 ms of cold-start latency per artifact. We present a formally bounded fixed-point layout engine paired with pure-Rust OpenType shaping (`rustybuzz`), vector LaTeX mathematics, and incremental PDF 1.7 serialization. Across 10,000 synthetic and production documents, our engine achieves a 29×–177× speedup over Typst, WeasyPrint, and Chromium while proving zero out-of-bounds geometry or buffer crashes.[^1]
:::

:::toc
:::

# 1. Introduction

Automated PDF generation underpins scientific publishing, financial reporting, legal contracting, and AI agent workflows. Traditional stacks force a trade-off between **expressiveness** (browser engines with massive memory footprints) and **determinism** (multi-gigabyte TeX installations).[^2]

## 1.1 Key Contributions

- **Bounded Fixed-Point Geometry:** Every coordinate is represented in centipoints (`1 pt = 100 cpt`), eliminating IEEE-754 rounding drift across architectures.
- **Pure-Rust OpenType & BiDi:** Full HarfBuzz GSUB/GPOS shaping with multi-font fallback chains and `/ActualText` preservation.
- **Native Mathematical Typesetting:** Display equations compile directly into 2D vector primitives and subsetted TrueType glyphs.

# 2. Mathematical Formulation

Given a sequence of glyph boxes $g_1, g_2, \dots, g_n$ with advances $w_i \in \mathbb{Z}_{\ge 0}$ and line budget $W > 0$, the cumulative line-badness objective is defined as:

$$
\mathcal{L}(\theta) = \sum_{i=1}^{n} \frac{(W - \sum_{j \in B_i} w_j)^2 + \lambda \sqrt{\epsilon + \|\theta\|_2^2}}{n} \tag{1}
$$

For affine coordinate transforms mapping top-down layout centipoints $(x, y)$ to bottom-up PDF user space $(x', y')$ on a page of height $H$:

$$
\begin{bmatrix} x' \\ y' \\ 1 \end{bmatrix} = \begin{bmatrix} 1 & 0 & 0 \\ 0 & -1 & H \\ 0 & 0 & 1 \end{bmatrix} \begin{bmatrix} x \\ y \\ 1 \end{bmatrix} \tag{2}
$$

Inline complexity remains strictly linear: $O(n)$ per layout pass with peak working set $M \le 12\text{ MB}$ and zero heap fragmentation.

# 3. Reference Algorithm

```rust
/// Fixed-point greedy line-wrapping with strict progress guarantee.
pub fn wrap_tokens(widths: &[u32], max_w: u32) -> Vec<usize> {
    let mut breaks = Vec::new();
    let mut line_w: u32 = 0;
    for (idx, &w) in widths.iter().enumerate() {
        if line_w > 0 && line_w.saturating_add(w) > max_w {
            breaks.push(idx); // guaranteed progress: at least 1 token per line
            line_w = w;
        } else {
            line_w = line_w.saturating_add(w);
        }
    }
    breaks
}
```

# 4. Empirical Evaluation

:::table
align: l,r,r,r
Engine | Warm p50 (ms) | Peak RSS (MB) | Speedup
RattleDoc v2.5 (MCP) | 3.47 | 4.30 | 332×
RattleDoc v2.5 (CLI) | 6.49 | 12.13 | 177×
Typst 0.15.1 | 207.68 | 27.16 | 5.5×
WeasyPrint | 1,054.06 | 56.62 | 1.1×
Headless Chrome | 1,151.55 | 142.31 | 1.0×
:::

[^1]: All 86 safety theorems are machine-checked in AnTT with zero unproven axioms (`axioms: none`).
[^2]: Full benchmark harness and reproducible fixtures are published in the RattleDoc repository under `bench/`.
"#,
    },
    Template {
        id: "whitepaper",
        name: "Enterprise Technical Whitepaper",
        category: "Publication",
        badge: "Long-Form",
        content: r##"---
mode: report
page: a4
theme: slate
title: Architecture Whitepaper
subtitle: Spatial Document Systems & Zero-Browser Infrastructure v2.7
author: Systems Architecture Group
date: December 2026
footer: Architecture Whitepaper · Spatial Document Systems · Page {page} of {pages}
---

:::cover
badge: ARCHITECTURE WHITEPAPER · v2.7
title: Architecture Whitepaper
subtitle: Spatial Document Systems & Zero-Browser Infrastructure at Global Scale
meta: Systems Architecture Group · Verified Engine · December 2026
:::

# 1. Executive Architecture Overview

Document rendering is the hidden bottleneck in modern SaaS and AI agent architectures. Teams routinely run fleets of 2 GB container images with headless Chromium solely to print reports, contracts, statements, and pitch decks.[^1]

:::kpi
Latency | 3.4 ms | -99.7% vs Chrome | up
Throughput | 7.8k/s | Batch mode | up
Memory | 4.3 MB | 33× leaner | up
Integrity | Signed | PDF/A-3b + AnTT | neutral
:::

:::chart bar
title: Engine Throughput & Cold-Start Efficiency (Speedup vs Chrome)
unit: ×
RattleDoc MCP | 332 | #2563EB
RattleDoc CLI | 177 | #0EA5E9
Typst 0.15 | 6 | #64748B
WeasyPrint | 1 | #94A3B8
:::

# 2. System Architecture & Formats

## 2.1 Universal Input Pipeline

RattleDoc accepts **Markdown (`.md`)**, **HTML+CSS (`--html`)**, **Structured JSON** (`invoice`, `statement`, `report`), and declarative **`.rdoc`** — all converging into one deterministic fixed-point layout engine.

:::svg
width: 440
height: 110
caption: Single-binary zero-browser rendering pipeline (Input -> Layout -> Signed PDF / PPTX / PNG)
<svg viewBox="0 0 440 110" xmlns="http://www.w3.org/2000/svg">
  <rect x="8" y="25" width="94" height="58" rx="10" fill="#EFF6FF" stroke="#2563EB" stroke-width="1.5"/>
  <rect x="122" y="25" width="96" height="58" rx="10" fill="#F0FDF4" stroke="#16A34A" stroke-width="1.5"/>
  <rect x="238" y="25" width="90" height="58" rx="10" fill="#FAF5FF" stroke="#7C3AED" stroke-width="1.5"/>
  <rect x="348" y="25" width="84" height="58" rx="10" fill="#0F172A"/>
  <line x1="102" y1="54" x2="122" y2="54" stroke="#64748B" stroke-width="2"/>
  <line x1="218" y1="54" x2="238" y2="54" stroke="#64748B" stroke-width="2"/>
  <line x1="328" y1="54" x2="348" y2="54" stroke="#64748B" stroke-width="2"/>
  <circle cx="55" cy="54" r="14" fill="#2563EB"/>
  <circle cx="170" cy="54" r="14" fill="#16A34A"/>
  <circle cx="283" cy="54" r="14" fill="#7C3AED"/>
  <circle cx="390" cy="54" r="14" fill="#38BDF8"/>
</svg>
:::

## 2.2 Cryptographic & Archival Guarantees

- **PDF/A-3b + Factur-X / ZUGFeRD (EN 16931):** Embedded XML with sRGB ICC profile and XMP metadata.
- **PAdES / PKCS#7 RSA-SHA256 Signing:** Tamper-evident signatures verified by Adobe Acrobat and Poppler `pdfsig`.
- **AES-128 Encryption:** ISO 32000-1 V=4 R=4 encryption for confidential statements and contracts.

# 3. Migration Playbook

```python
from rattledoc import RattleDoc

rd = RattleDoc()
# Render any Markdown report with Auto-TOC, Math, Syntax Highlighting & PDF Bookmarks
pdf = rd.render_markdown(open("quarterly_review.md").read(), toc=True, theme="ocean")
open("quarterly_review.pdf", "wb").write(pdf)
```

[^1]: Measured against Chrome 130+ headless containers running on 4-vCPU cloud instances.
"##,
    },
    Template {
        id: "contract-nda",
        name: "Mutual NDA & Services Agreement",
        category: "Legal",
        badge: "Signed",
        content: r#"---
mode: report
page: letter
theme: slate
title: Mutual Non-Disclosure Agreement
subtitle: Confidential Commercial & Technical Exchange
footer: Mutual Non-Disclosure Agreement · Strictly Confidential · Page {page} of {pages}
---

# MUTUAL NON-DISCLOSURE AGREEMENT

**Effective Date:** December 21, 2026  ·  **Agreement ID:** `NDA-2026-8841`

This Mutual Non-Disclosure Agreement (**"Agreement"**) is entered into by and between:

:::columns 2
### Disclosing / Receiving Party A
**Helios Labs, Inc.**
548 Market Street, Suite 41200
San Francisco, CA 94104, USA
legal@helioslabs.io
:::col
### Disclosing / Receiving Party B
**Nordic Cloud Systems AG**
Bahnhofstrasse 42
8001 Zurich, Switzerland
counsel@nordiccloud.ch
:::

---

## 1. Purpose & Definition of Confidential Information

The parties wish to explore a commercial engineering partnership (the **"Purpose"**). **"Confidential Information"** means any non-public technical, financial, product, architectural, security, or customer information disclosed in written, electronic, or oral form that is designated as confidential or that reasonably should be understood to be confidential given the nature of the information.

## 2. Key Commercial Terms Schedule

:::table
align: l,l
Provision | Agreed Standard Term
Confidentiality Survival Period | Three (3) years from the Effective Date
Permitted Recipients | Employees, officers, and bound advisors on a strict need-to-know basis
Security Standard | Industry-standard encryption at rest (AES-256) and in transit (TLS 1.3)
Return or Destruction | Within ten (10) business days of written request
Governing Law & Venue | State of Delaware, USA (exclusive federal and state jurisdiction)
:::

## 3. Obligations & Standard Exclusions

1. **Non-Disclosure:** Each Receiving Party shall hold Confidential Information in strict confidence using at least the same degree of care it uses to protect its own proprietary data, and in no event less than reasonable care.
2. **Exclusions:** Obligations shall not apply to information that (a) becomes publicly available without breach; (b) was lawfully known prior to disclosure; (c) is independently developed without reference to Confidential Information; or (d) is required to be disclosed by court order with prompt prior notice.
3. **No License:** Nothing in this Agreement grants any intellectual property license, patent right, or obligation to enter into a subsequent transaction.

:::callout info
title: Cryptographic Integrity Notice
This agreement supports native PAdES RSA-SHA256 digital signatures (`rattledoc --sign cert.pem key.pem`) and AES-128 password encryption (`--password`) for tamper-evident execution and archival compliance.
:::

## 4. Execution & Authorized Signatures

IN WITNESS WHEREOF, the parties have executed this Mutual Non-Disclosure Agreement by their duly authorized representatives as of the Effective Date written above.

:::signature
Elena Vance | General Counsel, Helios Labs, Inc. | 2026-12-21
Lukas Weber | Managing Director, Nordic Cloud Systems AG | 2026-12-21
:::
"#,
    },
    Template {
        id: "certificate",
        name: "Certificate of Achievement",
        category: "Credential",
        badge: "Landscape",
        content: r##"---
mode: report
page: a4-landscape
theme: ocean
title: Certificate of Achievement
footer: Credential ID RTD-2026-9942 · Verify via QR or https://verify.rattledoc.dev
---

:::svg
width: 72
height: 72
align: center
<svg viewBox="0 0 80 80" xmlns="http://www.w3.org/2000/svg">
  <circle cx="40" cy="40" r="36" fill="#EFF6FF" stroke="#2563EB" stroke-width="3"/>
  <circle cx="40" cy="40" r="28" fill="none" stroke="#93C5FD" stroke-width="1.5"/>
  <polygon points="40,16 46,31 62,31 49,40 54,56 40,46 26,56 31,40 18,31 34,31" fill="#2563EB"/>
</svg>
:::

# CERTIFICATE OF ACHIEVEMENT

**THIS CREDENTIAL IS PROUDLY AWARDED TO**

## **Jordan Taylor**

For demonstrating mastery in **Distributed Systems Architecture & Formal Software Verification**, completing all capstone engineering milestones with highest distinction in the **2026 Global Systems Fellowship**.

---

:::columns 2
### Credential Details
- **Program:** Global Systems Fellowship — Cohort 12
- **Issued On:** December 21, 2026
- **Credential ID:** `RTD-2026-9942`
- **Honors:** Summa Cum Laude (Top 2%)
:::col
:::qr
data: https://verify.rattledoc.dev/cred/RTD-2026-9942
size: 82
align: right
caption: Scan to verify credential
:::
:::

:::signature
Dr. Maya Lin | Program Director, Systems Institute | 2026-12-21
David Okafor | Chair of Engineering Review | 2026-12-21
:::
"##,
    },
    Template {
        id: "api-docs",
        name: "Developer API Reference",
        category: "Engineering",
        badge: "Syntax Code",
        content: r##"---
mode: report
page: a4
theme: slate
title: RattleDoc v2.5 REST & MCP API Reference
subtitle: Zero-Chrome Document Rendering Endpoints for Agents & Backends
author: Platform Engineering
date: December 2026
footer: RattleDoc API Reference v2.5 · Page {page} of {pages}
---

# RattleDoc REST & MCP API Reference

Base URL: `http://127.0.0.1:18420`  ·  Protocol: **HTTP/1.1 Keep-Alive** + **MCP JSON-RPC 2.0 (stdio)**

:::toc
:::

## 1. Authentication & Rate Limits

Pass `Authorization: Bearer <API_KEY>` when `RATTLEDOC_API_KEYS` is set in the environment. Keep-alive connections sustain **500+ PDFs/sec** on 4 vCPUs with ~5 MB RAM.

## 2. Endpoints Overview

:::table
align: l,l,l
Method & Path | Input Format | Output
`POST /v1/render/markdown` | GitHub Flavored Markdown + Math + TOC | Vector PDF (`application/pdf`)
`POST /v1/render/html` | HTML5 + CSS + `{{Mustache}}` JSON | Vector PDF (`application/pdf`)
`POST /v1/render/pdf` | Declarative `.rdoc` + Brand Kit | Vector PDF (`application/pdf`)
`POST /v1/render/invoice` | Structured JSON (`i128` math + Factur-X) | Vector PDF / PDF/A-3b
`POST /v1/merge` | Base64 PDF array | Merged PDF Packet
`POST /v1/render/pptx` | `.rdoc` slide deck | Native PowerPoint `.pptx`
:::

## 3. Quickstart Examples

### Render Markdown with Auto-TOC & Syntax Highlighting (`curl`)

```bash
curl -X POST http://127.0.0.1:18420/v1/render/markdown \
  -H "Content-Type: application/json" \
  -d '{"markdown": "# Spec\n\n[TOC]\n\n$$E = mc^2$$", "theme": "ocean"}' \
  --output spec.pdf
```

### TypeScript / Node.js SDK

```typescript
import { RattleDoc } from "rattledoc";

const rd = new RattleDoc();
const pdf = await rd.renderMarkdown(source, { toc: true, theme: "slate" });
await fs.writeFile("spec.pdf", pdf);
```

### Python SDK

```python
from rattledoc import RattleDoc

rd = RattleDoc()
pdf_bytes = rd.render_html(html, data={"customer": "Nordic Cloud"}, password="SECRET")
```
"##,
    },
    Template {
        id: "newsletter",
        name: "Product & Engineering Dispatch",
        category: "Editorial",
        badge: "Multi-Col",
        content: r#"---
mode: report
page: letter
theme: warm
title: The Systems Dispatch — Issue #42
subtitle: Weekly Engineering Changelog, Benchmarks & Deep Dives
author: Editorial & Core Infra Team
date: December 21, 2026
footer: The Systems Dispatch · Issue #42 · Page {page} of {pages}
---

:::cover
badge: ISSUE #42 · DECEMBER 2026
title: The Systems Dispatch
subtitle: Shipping Zero-Chrome Universal Documents — Markdown, Math, Code & Cryptographic PDFs
meta: Published Weekly · 14,200 Engineering Readers
:::

:::kpi
Release Latency | 3.5 ms | -99.7% vs Chrome | up
Supported Formats | 6 | MD/HTML/JSON/PDF/PPTX | up
Binary Footprint | 4.0 MB | Zero deps | neutral
:::

# Headline: One Engine for Every Document

This week we retired three legacy rendering microservices—a headless Chromium pool for HTML reports, a TeX container for research briefs, and a Python worker for PowerPoint exports—replacing all three with a single 4 MB binary.

:::columns 2
## What Shipped This Week
- **First-Class Markdown (`--md`):** Drop any `.md` file in and get clickable PDF bookmarks, GitHub alerts, footnotes, and highlighted code.
- **Native LaTeX Math:** Crisp 2D fractions, radicals, summations, and matrices rendered directly as PDF vectors.
- **PAdES Digital Signatures:** Cryptographically sign contracts and compliance packets with zero OpenSSL dependencies.
:::col
## Spotlight Benchmark
- **MCP Persistent Render:** `3.47 ms` p50 (`4.3 MB` RAM)
- **CLI Markdown/HTML:** `6.49 ms` p50 (`29×` faster than Typst)
- **Batch Throughput:** `7,787 PDFs/sec` on Apple Silicon
- **Output Size:** `28 KB` avg with 20× TrueType subsetting
:::

:::callout success
title: Tip of the Week
Pass `--toc` on any long Markdown file (`rattledoc --md handbook.md handbook.pdf --toc`) to generate an exact 2-pass clickable Table of Contents and collapsible PDF sidebar bookmarks automatically.
:::
"#,
    },
    Template {
        id: "canvas-3d-dashboard",
        name: "Canvas, Chart.js & 3D WebGL Report",
        category: "Analytics & Graphics",
        badge: "Canvas + 3D",
        content: r##"---
mode: report
page: a4
theme: slate
title: Real-Time Vector Telemetry & 3D Surface Analytics
subtitle: Native HTML5 Canvas 2D, Chart.js & Painter-Sorted 3D WebGL Vectors — Zero Chromium
author: Quantitative Systems & Graphics Lab
date: December 21, 2026
footer: RattleDoc 3.0 Vector Graphics Report · Zero Browser · Page {page} of {pages}
---

:::cover
badge: RATTLEDOC 3.0 · VECTOR GRAPHICS REPORT
title: Real-Time Telemetry, Chart.js & 3D Surface Analytics
subtitle: Native HTML5 Canvas 2D JS, multi-series Chart.js & shaded 3D WebGL surfaces compiled directly to infinite-DPI PDF vectors
meta: Quantitative Systems Lab · Zero V8 · Zero Chromium · December 21, 2026
:::

:::kpi
Canvas Render | 1.9 ms | Zero V8 / Chrome | up
Chart.js Engine | Native | Infinite-DPI PDF | up
3D Surface Mesh | 256 faces | Painter + Phong | up
Peak Memory | 4.8 MB | 30× leaner RSS | up
:::

# 1. Live HTML5 Canvas 2D Telemetry & Waveform

Executed directly inside RattleDoc's zero-V8 JavaScript 2D canvas runtime — every arc, Bézier spline, and TrueType label compiles into pure resolution-independent PDF vector paths deterministic at `--frame <ms>`.

:::canvas
width: 480
height: 155
caption: Radial SLA telemetry gauge & dual-harmonic waveform synthesized via JS Canvas 2D (deterministic at --frame)
const w = width;
const h = height;
ctx.fillStyle = '#0B0E14';
ctx.fillRect(0, 0, w, h);
ctx.strokeStyle = '#1E293B';
ctx.lineWidth = 1;
ctx.strokeRect(1, 1, w - 2, h - 2);
const gx = 92;
const gy = 88;
const r = 46;
ctx.strokeStyle = '#1E293B';
ctx.lineWidth = 10;
ctx.beginPath();
ctx.arc(gx, gy, r, 0.75 * Math.PI, 2.25 * Math.PI, false);
ctx.stroke();
ctx.strokeStyle = '#38BDF8';
ctx.lineWidth = 10;
ctx.beginPath();
ctx.arc(gx, gy, r, 0.75 * Math.PI, 2.02 * Math.PI, false);
ctx.stroke();
ctx.fillStyle = '#F8FAFC';
ctx.font = 'bold 15px Inter';
ctx.textAlign = 'center';
ctx.fillText('94.8%', gx, gy + 5);
ctx.fillStyle = '#94A3B8';
ctx.font = '8.5px Inter';
ctx.fillText('SLA HEALTH', gx, gy + 24);
const phase = frame * 0.004;
ctx.strokeStyle = '#1E293B';
ctx.lineWidth = 0.7;
for (let g = 0; g <= 3; g++) {
  const gy2 = 36 + g * 30;
  ctx.beginPath();
  ctx.moveTo(176, gy2);
  ctx.lineTo(w - 18, gy2);
  ctx.stroke();
}
ctx.strokeStyle = '#38BDF8';
ctx.lineWidth = 2.2;
ctx.beginPath();
for (let i = 0; i <= 48; i++) {
  const px = 176 + i * 5.9;
  const py = 82 + Math.sin(i * 0.28 + phase) * 28 + Math.sin(i * 0.62 - phase) * 9;
  if (i === 0) { ctx.moveTo(px, py); } else { ctx.lineTo(px, py); }
}
ctx.stroke();
ctx.strokeStyle = '#10B981';
ctx.lineWidth = 1.6;
ctx.beginPath();
for (let i = 0; i <= 48; i++) {
  const px = 176 + i * 5.9;
  const py = 82 + Math.cos(i * 0.22 + phase) * 18;
  if (i === 0) { ctx.moveTo(px, py); } else { ctx.lineTo(px, py); }
}
ctx.stroke();
ctx.fillStyle = '#E2E8F0';
ctx.font = 'bold 10px Inter';
ctx.textAlign = 'left';
ctx.fillText('Live Telemetry Gauge & Harmonic Signal', 14, 19);
:::

# 2. Multi-Series Chart.js Smooth Line & Bar Comparison

Drop standard `Chart.js` configurations straight into `.rdoc` or HTML `<script>` blocks for smooth cubic Bézier curves and multi-series grouped bar comparisons.

:::chartjs
width: 480
height: 175
caption: Multi-series smooth throughput & latency trajectory compiled directly from Chart.js config
{
  type: 'line',
  data: {
    labels: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'],
    datasets: [
      {
        label: 'Vector Pipeline (k/s)',
        data: [180, 290, 410, 560, 720, 910],
        borderColor: '#2563EB',
        fill: true,
        tension: 0.4,
      },
      {
        label: 'Target Capacity (k/s)',
        data: [220, 310, 390, 480, 610, 760],
        borderColor: '#10B981',
        fill: false,
        tension: 0.35,
      }
    ]
  },
  options: { plugins: { title: { text: 'Monthly Render Throughput vs Target' } } }
}
:::

===

# 3. Regional Cluster Bar Comparison

:::chartjs
width: 480
height: 175
caption: Grouped multi-series bar comparison across production regions (Q3 vs Q4 2026)
{
  type: 'bar',
  data: {
    labels: ['US-East', 'EU-Central', 'AP-South', 'US-West'],
    datasets: [
      {
        label: 'Q3 Volume (M)',
        data: [14.2, 11.8, 9.4, 12.6],
        backgroundColor: '#64748B',
      },
      {
        label: 'Q4 Volume (M)',
        data: [24.8, 19.5, 16.9, 21.4],
        backgroundColor: '#2563EB',
      }
    ]
  },
  options: { plugins: { title: { text: 'Regional Document Volume Comparison (Millions)' } } }
}
:::

# 4. Shaded 3D WebGL Volatility Surface

Painter-sorted perspective projection with Lambert + Phong specular shading — rendered in pure Rust with zero GPU driver dependencies and controllable camera yaw via `--frame <ms>`.

:::3d
width: 480
height: 210
scene: surface
palette: cobalt
title: Implied Volatility & Loss Landscape Surface
yaw: 38
pitch: 28
grid: 16
caption: Pure-Rust 3D WebGL-Lite shaded volatility surface (cobalt palette, 256 painter-sorted polygons)
:::

:::callout info
title: Deterministic Frame Capture (--frame)
Pass `--frame 500` on the CLI or `"frame_ms": 500` in REST / MCP calls to freeze HTML5 `<canvas>` animations, 3D camera rotations, and CSS `@keyframes` transitions at any exact millisecond.
:::
"##,
    },
];

pub fn find_template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}
