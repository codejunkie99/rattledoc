#!/usr/bin/env python3
"""
Standalone ReportLab PDF generator matching examples/{report,deck,invoice}.rdoc
for apples-to-apples cold-start latency and peak RSS benchmarking.

Usage:
  python3 bench/reportlab_runner.py <report|deck|invoice> <output.pdf>
"""

from __future__ import annotations

import sys
from reportlab.lib import colors
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle, getSampleStyleSheet
from reportlab.pdfgen import canvas
from reportlab.platypus import (
    Paragraph,
    SimpleDocTemplate,
    Spacer,
    Table,
    TableStyle,
)

SLATE_DARK = colors.HexColor("#0F172A")
SLATE_TEXT = colors.HexColor("#1E293B")
SLATE_MUTED = colors.HexColor("#64748B")
SLATE_SURFACE = colors.HexColor("#F4F6F9")
SLATE_BORDER = colors.HexColor("#CBD5E1")
ACCENT_BLUE = colors.HexColor("#2563EB")
OCEAN_DARK = colors.HexColor("#0C4A6E")
OCEAN_ACCENT = colors.HexColor("#0284C7")
OCEAN_SURFACE = colors.HexColor("#F0F9FF")
GREEN = colors.HexColor("#16A34A")
AMBER = colors.HexColor("#D97706")
RED = colors.HexColor("#DC2626")


def build_report(out_path: str) -> None:
    doc = SimpleDocTemplate(
        out_path,
        pagesize=A4,
        leftMargin=48,
        rightMargin=48,
        topMargin=54,
        bottomMargin=52,
    )
    styles = getSampleStyleSheet()
    body = ParagraphStyle("Body", parent=styles["Normal"], fontName="Helvetica", fontSize=10, leading=14.5, textColor=SLATE_TEXT)
    h1 = ParagraphStyle("H1", parent=styles["Heading1"], fontName="Helvetica-Bold", fontSize=15, leading=19, textColor=SLATE_DARK, spaceBefore=12, spaceAfter=6)
    code_s = ParagraphStyle("Code", parent=styles["Code"], fontName="Courier", fontSize=8.5, leading=11.5, backColor=SLATE_SURFACE, leftIndent=8, rightIndent=8)

    story = []
    # Cover banner
    cover_tbl = Table(
        [[Paragraph(
            "<font size=8 color='#93C5FD'><b>ENGINEERING BENCHMARK REPORT</b></font><br/>"
            "<font size=18 color='#FFFFFF'><b>Q4 Systems Performance &amp; Formal Verification Report</b></font><br/>"
            "<font size=10 color='#CBD5E1'>Deterministic fixed-point layout, pure vector PDF 1.4 emission, and verified PNG slide rasterization in Rattle</font><br/>"
            "<font size=8 color='#94A3B8'>Platform Engineering | December 19, 2026 | Rev 1.0</font>",
            body,
        )]],
        colWidths=[A4[0] - 96],
    )
    cover_tbl.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, -1), SLATE_DARK),
        ("LEFTPADDING", (0, 0), (-1, -1), 16),
        ("RIGHTPADDING", (0, 0), (-1, -1), 16),
        ("TOPPADDING", (0, 0), (-1, -1), 16),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 16),
    ]))
    story.append(cover_tbl)
    story.append(Spacer(1, 12))

    # KPI Row
    kpis = [
        ("Cold PDF Latency", "2.8 ms", "-99.6% vs Chrome"),
        ("Static Binary", "0.96 MB", "Zero runtime deps"),
        ("Formal Proofs", "100%", "Total core crates"),
        ("Peak RSS", "5.4 MB", "-98% vs Headless"),
    ]
    kpi_cells = [
        Paragraph(f"<font size=8 color='#64748B'>{l}</font><br/><font size=15 color='#0F172A'><b>{v}</b></font><br/><font size=8 color='#16A34A'>{d}</font>", body)
        for l, v, d in kpis
    ]
    cw = (A4[0] - 96) / 4.0
    kpi_tbl = Table([kpi_cells], colWidths=[cw] * 4)
    kpi_tbl.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, -1), SLATE_SURFACE),
        ("BOX", (0, 0), (-1, -1), 0.75, SLATE_BORDER),
        ("INNERGRID", (0, 0), (-1, -1), 0.75, SLATE_BORDER),
        ("LINEABOVE", (0, 0), (-1, 0), 2.5, ACCENT_BLUE),
        ("PADDING", (0, 0), (-1, -1), 8),
    ]))
    story.append(kpi_tbl)
    story.append(Spacer(1, 10))

    story.append(Paragraph("1. Executive Summary", h1))
    story.append(Paragraph(
        "The <b>RattleDoc</b> layout engine replaces heavyweight browser-based PDF pipelines with a "
        "<i>formally verified</i>, zero-dependency static x86-64 Linux executable. By formulating layout "
        "geometry exclusively in unsigned integer centipoints (1 pt = 100 cpt) and using exact Adobe "
        "Standard 14 AFM character width tables, the engine eliminates floating-point nondeterminism "
        "while making safety, termination, and containment proofs tractable in AnTT.",
        body,
    ))
    story.append(Spacer(1, 8))

    # 2-column summary
    col_tbl = Table(
        [[
            Paragraph("<b>Architectural Strengths</b><br/>- Single-pass O(N) line-oriented .rdoc parser.<br/>- Shared flat arena-indexed DisplayList IR.<br/>- Deterministic integer Bezier curves &amp; xref.", body),
            Paragraph("<b>Formal Guarantees (AnTT)</b><br/>- Totality: zero panics, guaranteed termination.<br/>- Containment: all primitives inside page bounds.<br/>- Framing: verified PNG CRC-32 &amp; PDF xref.", body),
        ]],
        colWidths=[(A4[0] - 96) / 2.0] * 2,
    )
    col_tbl.setStyle(TableStyle([("VALIGN", (0, 0), (-1, -1), "TOP"), ("RIGHTPADDING", (0, 0), (0, 0), 12)]))
    story.append(col_tbl)
    story.append(Spacer(1, 10))

    story.append(Paragraph("2. Core Verification Architecture", h1))
    story.append(Paragraph(
        "#![targets(\"x86_64-linux\")]<br/>#[total]<br/>"
        "pub fn afm_to_cpt(afm_sum: u64, font_size_cpt: u32) -&gt; u32 {<br/>"
        "&nbsp;&nbsp;&nbsp;&nbsp;(((afm_sum * (font_size_cpt as u64)) + 500) / 1000) as u32<br/>}",
        code_s,
    ))
    story.append(Spacer(1, 10))

    story.append(Paragraph("3. Subsystem Verification &amp; Performance Matrix", h1))
    rows = [
        ["Crate", "Responsibility", "LOC", "Latency", "Primary Formal Invariant"],
        ["crates/model", "Shared IR, PageDims, Theme", "280", "0.01 ms", "Valid margins & slice bounds"],
        ["crates/metrics", "Standard 14 AFM & word wrap", "320", "0.15 ms", "222 <= width <= 1015, overflow-free"],
        ["crates/parser", "Line-oriented .rdoc parser", "650", "0.25 ms", "Total O(N) termination, ASCII arena"],
        ["crates/layout", "Pagination, columns, charts", "1100", "0.85 ms", "Page-bound containment on all ops"],
        ["crates/pdf", "Vector PDF 1.4 & xref table", "520", "0.45 ms", "Monotonic offsets & balanced strings"],
        ["crates/png", "RGB8 FB, glyph atlas, PNG", "780", "4.80 ms", "Bounds-proven pixels & CRC-32/Adler-32"],
        ["crates/cli", "Thin unconfined CLI runner", "180", "0.20 ms", "Maps I/O errors cleanly to exit code"],
        ["parser/frontmatter", "Key-value YAML header parser", "140", "0.03 ms", "Clamped page size & theme lookup"],
        ["parser/inline", "Bold, italic, code scanner", "160", "0.08 ms", "Linear scan, zero unmatched loops"],
        ["parser/blocks", "Fenced directive state machine", "350", "0.14 ms", "Bounded container depth <= 2"],
        ["layout/flow", "Paragraph orphan/widow guard", "240", "0.22 ms", "Cursor monotonicity, finite pages"],
        ["layout/table", "Auto widths & header repeat", "290", "0.25 ms", "Sum of col widths == content_w"],
        ["layout/chart", "Bar & horizontal bar charts", "210", "0.12 ms", "Clamped radii & non-zero max_val"],
        ["layout/cards", "KPI cards & callout boxes", "190", "0.14 ms", "Exact card gutter conservation"],
        ["layout/slide", "16:9 slide & cover templates", "170", "0.12 ms", "Strict 1-to-1 slide clipping"],
        ["pdf/stream", "Graphics & text operators", "220", "0.25 ms", "Underflow-free Y-flip & Bezier k"],
        ["pdf/fmt", "Fixed-point decimal formatter", "130", "0.10 ms", "Pure ASCII numeric output"],
        ["pdf/xref", "20-byte xref & trailer writer", "170", "0.10 ms", "Exact 20-byte entries & root ref"],
        ["png/fb", "Bounds-proven RGB8 canvas", "120", "0.30 ms", "len == width * height * 3"],
        ["png/draw", "2x2 SSAA rounded rects & lines", "260", "1.90 ms", "Clamped clip bounds, alpha <= 255"],
        ["png/glyphs", "Embedded 12x20 glyph atlas", "220", "2.10 ms", "Index < 95, bilinear bounds-safe"],
        ["png/encode", "Stored zlib + CRC-32 + IEND", "180", "0.50 ms", "len + nlen == 65535, FCHECK % 31 == 0"],
    ]
    tbl = Table(rows, repeatRows=1, colWidths=[92, 130, 38, 52, 187])
    ts = [
        ("BACKGROUND", (0, 0), (-1, 0), SLATE_DARK),
        ("TEXTCOLOR", (0, 0), (-1, 0), colors.white),
        ("FONTNAME", (0, 0), (-1, 0), "Helvetica-Bold"),
        ("FONTNAME", (0, 1), (-1, -1), "Helvetica"),
        ("FONTSIZE", (0, 0), (-1, -1), 8),
        ("ALIGN", (2, 0), (3, -1), "RIGHT"),
        ("LINEBELOW", (0, 0), (-1, -1), 0.4, SLATE_BORDER),
        ("PADDING", (0, 0), (-1, -1), 4.5),
    ]
    for r in range(2, len(rows), 2):
        ts.append(("BACKGROUND", (0, r), (-1, r), SLATE_SURFACE))
    tbl.setStyle(TableStyle(ts))
    story.append(tbl)

    def footer(c: canvas.Canvas, d) -> None:
        c.saveState()
        c.setFont("Helvetica", 8)
        c.setFillColor(SLATE_MUTED)
        c.drawString(48, A4[1] - 32, "Q4 Systems Performance Report")
        c.drawString(48, 28, f"Confidential - Engineering | Page {d.page}")
        c.restoreState()

    doc.build(story, onFirstPage=footer, onLaterPages=footer)


def build_deck(out_path: str) -> None:
    W, H = 960, 540
    c = canvas.Canvas(out_path, pagesize=(W, H))

    def slide_chrome(title: str, num: int) -> None:
        c.setFillColor(colors.white)
        c.rect(0, 0, W, H, fill=1, stroke=0)
        c.setFillColor(OCEAN_DARK)
        c.setFont("Helvetica-Bold", 24)
        c.drawString(44, H - 64, title)
        c.setStrokeColor(colors.HexColor("#BAE6FD"))
        c.setLineWidth(2)
        c.line(44, H - 76, W - 44, H - 76)
        c.setLineWidth(1)
        c.line(44, 38, W - 44, 38)
        c.setFont("Helvetica", 10)
        c.setFillColor(SLATE_MUTED)
        c.drawString(44, 22, "RattleDoc Engine")
        c.drawRightString(W - 44, 22, f"Slide {num} / 5")

    # Slide 1: Cover
    c.setFillColor(OCEAN_DARK)
    c.rect(0, 0, W, H, fill=1, stroke=0)
    c.setFillColor(OCEAN_ACCENT)
    c.rect(0, 0, 16, H, fill=1, stroke=0)
    c.setFillColor(colors.HexColor("#7DD3FC"))
    c.setFont("Helvetica-Bold", 11)
    c.drawString(64, 345, "ARCHITECTURE DECK")
    c.setFillColor(colors.white)
    c.setFont("Helvetica-Bold", 38)
    c.drawString(64, 295, "Formally Verified Document Layout")
    c.setFillColor(colors.HexColor("#E0F2FE"))
    c.setFont("Helvetica", 18)
    c.drawString(64, 255, "Zero-dependency vector PDF 1.4 & PNG slide rendering in 3 milliseconds")
    c.setFillColor(colors.HexColor("#BAE6FD"))
    c.setFont("Helvetica", 12)
    c.drawString(64, 200, "Rattle + AnTT Architecture | December 2026")
    c.showPage()

    # Slide 2: KPIs
    slide_chrome("Key Performance & Assurance Targets", 2)
    cards = [
        ("PDF Render Time", "2.8 ms", "Cold-start CLI"),
        ("Slide PNG Export", "6.2 ms", "1280x720 RGB8"),
        ("Binary Footprint", "0.96 MB", "Static x86-64"),
        ("Core Proof Scope", "100%", "Total AnTT core"),
    ]
    cw = (W - 88 - 48) / 4.0
    for i, (lbl, val, delta) in enumerate(cards):
        x = 44 + i * (cw + 16)
        c.setFillColor(OCEAN_SURFACE)
        c.setStrokeColor(colors.HexColor("#BAE6FD"))
        c.roundRect(x, 310, cw, 115, 6, fill=1, stroke=1)
        c.setFillColor(GREEN if i != 2 else OCEAN_ACCENT)
        c.rect(x, 421, cw, 4, fill=1, stroke=0)
        c.setFillColor(SLATE_MUTED)
        c.setFont("Helvetica", 11)
        c.drawString(x + 14, 396, lbl)
        c.setFillColor(OCEAN_DARK)
        c.setFont("Helvetica-Bold", 26)
        c.drawString(x + 14, 358, val)
        c.setFillColor(GREEN if i != 2 else SLATE_MUTED)
        c.setFont("Helvetica", 11)
        c.drawString(x + 14, 330, delta)
    c.showPage()

    # Slide 3: 2-Column + Code
    slide_chrome("Modular Architecture & Verified Pipeline", 3)
    c.setFillColor(OCEAN_DARK)
    c.setFont("Helvetica-Bold", 16)
    c.drawString(44, 420, "Six-Crate Design")
    c.setFont("Helvetica", 14)
    c.setFillColor(SLATE_TEXT)
    items = [
        "1. model: Frozen IR & PageDims invariants",
        "2. metrics: Exact Standard 14 AFM tables",
        "3. parser: Zero-crash .rdoc scanner",
        "4. layout: Pagination, tables, slides, charts",
        "5. pdf: Vector PDF 1.4 + monotonic xref",
        "6. png: RGB8 rasterizer + embedded atlas",
    ]
    for idx, line in enumerate(items):
        c.drawString(52, 385 - idx * 32, line)
    c.setFillColor(OCEAN_SURFACE)
    c.roundRect(496, 175, 420, 230, 6, fill=1, stroke=1)
    c.setFillColor(SLATE_TEXT)
    c.setFont("Courier", 11.5)
    code_lines = [
        "#[total]",
        "pub fn emit_pdf(scene: &DisplayList) -> Vec<u8>",
        "    requires { valid_scene scene }",
        "    ensures  { valid_pdf_1_4 result }",
        "{",
        "    write_document(scene)",
        "}",
    ]
    for idx, line in enumerate(code_lines):
        c.drawString(512, 378 - idx * 24, line)
    c.showPage()

    # Slide 4: Bar Chart
    slide_chrome("Cold-Start Latency Benchmark (5-Page Report)", 4)
    bars = [("RattleDoc", 3, GREEN), ("ReportLab", 85, OCEAN_ACCENT), ("WeasyPrint", 410, AMBER), ("Chrome", 890, RED)]
    base_y = 115
    max_h = 260.0
    for i, (name, val, col) in enumerate(bars):
        bx = 125 + i * 200
        bh = max(4.0, (val / 890.0) * max_h)
        c.setFillColor(col)
        c.roundRect(bx, base_y, 76, bh, 4, fill=1, stroke=0)
        c.setFillColor(OCEAN_DARK)
        c.setFont("Helvetica-Bold", 13)
        c.drawCentredString(bx + 38, base_y + bh + 10, f"{val} ms")
        c.setFont("Helvetica", 13)
        c.setFillColor(SLATE_TEXT)
        c.drawCentredString(bx + 38, base_y - 22, name)
    c.showPage()

    # Slide 5: Summary Table
    slide_chrome("Verification & Export Matrix", 5)
    c.setFont("Helvetica-Bold", 12)
    rows = [
        ("Vector PDF", "PDF 1.4 + Standard 14 Type1", "Monotonic xref, balanced strings", "2.8 ms"),
        ("Slide PNG", "1280x720 / 1600x900 RGB8", "Bounds-proven pixels, CRC-32", "6.2 ms"),
        ("Report PNG", "150 DPI A4 / Letter RGB8", "Stored zlib + Adler-32 framing", "11.5 ms"),
        ("Multi-Page Flow", "Orphan/widow + header repeat", "Page containment, col sum exact", "0.9 ms"),
    ]
    y = 400
    c.setFillColor(OCEAN_DARK)
    c.rect(44, y, W - 88, 32, fill=1, stroke=0)
    c.setFillColor(colors.white)
    c.drawString(56, y + 11, "Output Target")
    c.drawString(210, y + 11, "Format Specification")
    c.drawString(480, y + 11, "Verified Invariants")
    c.drawRightString(W - 56, y + 11, "Target Time")
    for idx, r in enumerate(rows):
        y -= 34
        if idx % 2 == 1:
            c.setFillColor(OCEAN_SURFACE)
            c.rect(44, y, W - 88, 34, fill=1, stroke=0)
        c.setFillColor(SLATE_TEXT)
        c.setFont("Helvetica", 12)
        c.drawString(56, y + 11, r[0])
        c.drawString(210, y + 11, r[1])
        c.drawString(480, y + 11, r[2])
        c.drawRightString(W - 56, y + 11, r[3])
    c.showPage()
    c.save()


def build_invoice(out_path: str) -> None:
    doc = SimpleDocTemplate(out_path, pagesize=A4, leftMargin=48, rightMargin=48, topMargin=48, bottomMargin=48)
    styles = getSampleStyleSheet()
    body = ParagraphStyle("Body", parent=styles["Normal"], fontName="Helvetica", fontSize=10, leading=14, textColor=SLATE_TEXT)
    story = []

    hdr = Table(
        [[
            Paragraph("<font size=24 color='#0F172A'><b>INVOICE</b></font>", body),
            Paragraph("<b>Invoice #:</b> INV-2026-0419<br/><b>Issued:</b> 2026-12-19<br/><b>Due:</b> 2027-01-18<br/><b>Terms:</b> Net 30 ACH/Wire", ParagraphStyle("R", parent=body, alignment=2)),
        ]],
        colWidths=[(A4[0] - 96) * 0.45, (A4[0] - 96) * 0.55],
    )
    story.append(hdr)
    story.append(Spacer(1, 14))

    parties = Table(
        [[
            Paragraph("<font size=8 color='#64748B'><b>BILL FROM</b></font><br/><b>Acme Verified Systems Inc.</b><br/>548 Market Street, Suite 400<br/>San Francisco, CA 94104<br/>EIN 84-2910482", body),
            Paragraph("<font size=8 color='#64748B'><b>BILL TO</b></font><br/><b>Orbital Robotics Corporation</b><br/>Attn: Accounts Payable<br/>1200 Innovation Parkway<br/>Austin, TX 78701", body),
        ]],
        colWidths=[(A4[0] - 96) / 2.0] * 2,
    )
    parties.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, -1), SLATE_SURFACE),
        ("BOX", (0, 0), (-1, -1), 0.75, SLATE_BORDER),
        ("PADDING", (0, 0), (-1, -1), 10),
    ]))
    story.append(parties)
    story.append(Spacer(1, 16))

    items = [
        ["Description", "Qty", "Unit Price", "Amount"],
        ["Formal Verification Audit - Core Layout Engine", "40 hrs", "$250.00", "$10,000.00"],
        ["RattleDoc Enterprise License (Annual Site Seat)", "1", "$4,800.00", "$4,800.00"],
        ["PDF 1.4 & PNG Rasterizer Custom Theme Integration", "12 hrs", "$200.00", "$2,400.00"],
        ["On-Call Verification & CI Pipeline Support (Q1)", "1", "$1,500.00", "$1,500.00"],
    ]
    tbl = Table(items, colWidths=[279, 55, 80, 85])
    tbl.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, 0), SLATE_DARK),
        ("TEXTCOLOR", (0, 0), (-1, 0), colors.white),
        ("FONTNAME", (0, 0), (-1, 0), "Helvetica-Bold"),
        ("ALIGN", (1, 0), (-1, -1), "RIGHT"),
        ("BACKGROUND", (0, 2), (-1, 2), SLATE_SURFACE),
        ("BACKGROUND", (0, 4), (-1, 4), SLATE_SURFACE),
        ("LINEBELOW", (0, 0), (-1, -1), 0.5, SLATE_BORDER),
        ("PADDING", (0, 0), (-1, -1), 7),
    ]))
    story.append(tbl)
    story.append(Spacer(1, 14))

    totals = Table(
        [
            ["", "Subtotal", "$18,700.00"],
            ["", "Volume Discount (5%)", "-$935.00"],
            ["", "Sales Tax (8.25%)", "$1,465.61"],
            ["", "Total Due", "$19,230.61"],
        ],
        colWidths=[269, 135, 95],
    )
    totals.setStyle(TableStyle([
        ("ALIGN", (2, 0), (2, -1), "RIGHT"),
        ("FONTNAME", (1, 3), (2, 3), "Helvetica-Bold"),
        ("BACKGROUND", (1, 3), (2, 3), SLATE_SURFACE),
        ("LINEABOVE", (1, 3), (2, 3), 1.5, SLATE_DARK),
        ("LINEBELOW", (1, 3), (2, 3), 1.5, SLATE_DARK),
        ("PADDING", (1, 0), (2, -1), 5),
    ]))
    story.append(totals)
    story.append(Spacer(1, 16))

    story.append(Paragraph(
        "<b>Payment Instructions &amp; Remittance</b><br/>"
        "Please include invoice number <b>INV-2026-0419</b> in the wire memo field. "
        "Domestic Wire / ACH Routing: 021000021, Account: 8842-1904-22.",
        body,
    ))
    doc.build(story)


def main() -> None:
    if len(sys.argv) != 3 or sys.argv[1] not in ("report", "deck", "invoice"):
        print("Usage: reportlab_runner.py <report|deck|invoice> <out.pdf>", file=sys.stderr)
        sys.exit(2)
    kind, out = sys.argv[1], sys.argv[2]
    {"report": build_report, "deck": build_deck, "invoice": build_invoice}[kind](out)


if __name__ == "__main__":
    main()
