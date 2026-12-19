# RattleDoc — Production & Monetization Launch Playbook

## What RattleDoc Can Do Right Now

RattleDoc ships as a **single ~1 MB zero-dependency native binary** (mechanically transpiled 1:1 from our formally verified **Anthropic Rattle** `.rt` engine + **86 AnTT machine-checked theorems** dual-kernel verified by `antt-core`):

1. **Instant Vector PDF 1.4 Engine (`~1–2 ms` Native O3 / `5.07 ms` Rattle ELF)**:
   - Reports, 16:9 widescreen slide decks, business invoices, proposals, investor updates, one-pagers, engineering RFCs, and executive resumes.
   - Zero external runtime (no Chromium, no Playwright, no Python, no LaTeX, no Docker needed on macOS/Windows/Linux).
   - 100% standards compliant (`qpdf --check` 0 warnings, `pdfinfo`, `pypdf`, `pdftotext`).
2. **Fast DEFLATE-Compressed PNG Slide Rasterizer**:
   - Sub-filtered RFC 1951 DEFLATE compression shrinks `1280x720` slides from `2.76 MB` down to **`~35–100 KB`** with metric-matched 2-bit antialiased Liberation typography.
   - 1-click **ZIP Slide Bundle** export (`document.pdf` + all `slide_01..N.png`).
3. **Production-Grade Liquid Glass Studio UI** (embedded directly inside the binary):
   - **8 ready-to-use commercial templates** (Series A Pitch Deck, Client Invoice, Executive Board Report, Consulting Proposal, Monthly Investor Update, Product One-Pager, Engineering RFC, Executive Resume).
   - **Brand Kit** (Theme presets, A4/Letter/16:9 page sizes, custom Primary/Accent hex colors, custom footer, and **Company Logo JPEG/PNG embedding** onto Page 1).
   - **Command Palette (`⌘K`)**, **Quick Block Inserter**, **Live Auto-Render**, **Draggable Split Pane**, **Full-Screen Slide Presenter**, **Local Saved Document Library**, and **Dual Engine Switcher** (Native O3 vs. Verified Rattle ELF).
4. **Built-In Production Agent REST API**:
   - `POST /v1/render/pdf` (raw `application/pdf` with `X-Render-Time-Ms` header)
   - `POST /v1/render/png` (DEFLATE-compressed PNG slides JSON or `?format=zip`)
   - `POST /v1/render/zip` (PDF + PNG slides ZIP archive)
   - `GET /v1/templates`, `GET /v1/health`
   - Bearer API key auth (`RATTLEDOC_API_KEYS`), per-IP sliding-window rate limiting (`RATTLEDOC_RATE_LIMIT`), 4 MB max body guard, and CORS.

---

## How to Sell RattleDoc for Real Revenue (2 Proven Tracks)

### Track 1: Sell the Native Desktop App ($29–$49 One-Time License)
1. **Cut a GitHub Release tag** (`git tag v1.0.0 && git push origin v1.0.0`):
   - `.github/workflows/release.yml` automatically builds native binaries for **macOS Apple Silicon**, **macOS Intel**, **Windows**, and **Linux** — zero Docker required for buyers.
2. **Code-sign & notarize macOS `.app` / `.dmg`** (requires Apple Developer Program, $99/yr):
   ```bash
   codesign --deep --force --options runtime --sign "Developer ID Application: YOUR NAME" RattleDoc.app
   xcrun notarytool submit RattleDoc.zip --apple-id YOU@EMAIL --team-id TEAMID --wait
   xcrun stapler staple RattleDoc.app
   ```
3. **Sell via Lemon Squeezy / Gumroad / Polar.sh**:
   - Upload the signed `RattleDoc-macOS-arm64.dmg` and `RattleDoc-Windows.exe`.
   - Price at **$39 one-time (Indie)** / **$99 (Team + Brand Kits)**.

### Track 2: Sell the Hosted AI-Agent PDF & Slide API ($29–$249/mo SaaS)
1. **Deploy the single binary to Google Cloud Run or Fly.io** (`< 5 MB` container, ~13 MB RAM — you can serve millions of PDFs/month on a $5–$20 server!):
   ```dockerfile
   FROM scratch
   COPY bin/rattledoc-native /rattledoc
   EXPOSE 8080
   ENTRYPOINT ["/rattledoc", "serve", "--host", "0.0.0.0", "--port", "8080"]
   ```
   Set environment variables:
   - `RATTLEDOC_API_KEYS=rdoc_live_xxx,rdoc_live_yyy`
   - `RATTLEDOC_RATE_LIMIT=300`
2. **Add Self-Serve Billing & API Key Provisioning**:
   - Put a thin Stripe + Clerk/Firebase Auth landing page in front of `/v1/render/*` (or use Stripe Payment Links + key table in Firestore/Postgres) with 3 tiers:
     - **Free Tier**: 250 renders/mo
     - **Pro ($49/mo)**: 50,000 renders/mo + Brand Kits + ZIP exports
     - **Scale ($249/mo)**: 500,000 renders/mo + SLA + Dedicated Rattle ELF verification audit log

### Recommended Next Engineering Milestones (Post-Launch V1.1)
- TrueType/OpenType Unicode font subsetting (`₹`, `€`, `£`, CJK, custom Google Fonts like Inter/Plus Jakarta Sans).
- Inline `:::image` block for arbitrary charts/screenshots anywhere in a document (beyond Page 1 company logo).
- Native Swift `WKWebView` / Tauri shell wrapper so macOS buyers get a standalone native window instead of a browser tab.
