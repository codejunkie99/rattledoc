#![allow(dead_code)]
//! Bidirectional structured `.rdoc` <-> Visual Block model + smart invoice/deck utilities.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct KpiItem {
    pub label: String,
    pub value: String,
    pub delta: String,
    pub tone: String, // "up" | "down" | "neutral"
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChartBar {
    pub label: String,
    pub value: String,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TotalRow {
    pub label: String,
    pub amount: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Slide,
    Cover {
        badge: String,
        title: String,
        subtitle: String,
        meta: String,
    },
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        text: String,
    },
    Bullets {
        items: Vec<String>,
    },
    Numbered {
        items: Vec<String>,
    },
    Kpi {
        items: Vec<KpiItem>,
    },
    Table {
        fenced: bool,
        align: String,
        rows: Vec<Vec<String>>,
    },
    Chart {
        style: String,
        title: String,
        unit: String,
        bars: Vec<ChartBar>,
    },
    Callout {
        kind: String,
        title: String,
        text: String,
    },
    Invoice {
        number: String,
        issued: String,
        due: String,
        currency: String,
        terms: String,
        from: String,
        to: String,
    },
    Totals {
        rows: Vec<TotalRow>,
    },
    Columns {
        left: String,
        right: String,
    },
    Code {
        lang: String,
        text: String,
    },
    Raw {
        text: String,
    },
}

impl Block {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Block::Slide => "Page Break",
            Block::Cover { .. } => "Cover Hero",
            Block::Heading { .. } => "Heading",
            Block::Paragraph { .. } => "Paragraph",
            Block::Bullets { .. } => "Bullet List",
            Block::Numbered { .. } => "Numbered List",
            Block::Kpi { .. } => "KPI Metrics",
            Block::Table { .. } => "Data Table",
            Block::Chart { .. } => "Bar Chart",
            Block::Callout { .. } => "Callout",
            Block::Invoice { .. } => "Invoice Details",
            Block::Totals { .. } => "Invoice Totals",
            Block::Columns { .. } => "Two Columns",
            Block::Code { .. } => "Code Block",
            Block::Raw { .. } => "Markup",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RdocDoc {
    pub fm_order: Vec<String>,
    pub fm: BTreeMap<String, String>,
    pub blocks: Vec<Block>,
}

impl RdocDoc {
    pub fn title(&self) -> String {
        self.fm
            .get("title")
            .cloned()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Untitled Document".to_string())
    }

    pub fn set_fm(&mut self, key: &str, val: String) {
        if !self.fm.contains_key(key) {
            self.fm_order.push(key.to_string());
        }
        self.fm.insert(key.to_string(), val);
    }

    pub fn page_count(&self) -> usize {
        self.blocks.iter().filter(|b| matches!(b, Block::Slide)).count() + 1
    }

    pub fn block_page_map(&self) -> Vec<usize> {
        let mut page = 0usize;
        let mut map = Vec::with_capacity(self.blocks.len());
        for b in &self.blocks {
            if matches!(b, Block::Slide) {
                page += 1;
            }
            map.push(page);
        }
        map
    }

    pub fn page_ranges(&self) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        let mut start = 0usize;
        for (idx, b) in self.blocks.iter().enumerate() {
            if matches!(b, Block::Slide) {
                ranges.push((start, idx));
                start = idx + 1;
            }
        }
        ranges.push((start, self.blocks.len()));
        ranges
    }

    pub fn insert_block_on_page(&mut self, page: usize, block: Block) {
        let ranges = self.page_ranges();
        let idx = ranges
            .get(page)
            .map(|&(_, end)| end)
            .unwrap_or(self.blocks.len());
        self.blocks.insert(idx, block);
    }

    pub fn add_blank_page(&mut self) -> usize {
        self.blocks.push(Block::Slide);
        let n = self.page_count();
        self.blocks.push(Block::Heading {
            level: 1,
            text: format!("Slide {n}"),
        });
        self.blocks.push(Block::Bullets {
            items: vec![
                "Add your key insight or metric here".to_string(),
                "Press + Add Block for KPIs, tables, or charts".to_string(),
            ],
        });
        n - 1
    }

    pub fn delete_page(&mut self, page: usize) -> bool {
        let ranges = self.page_ranges();
        if ranges.len() <= 1 || page >= ranges.len() {
            return false;
        }
        let mut pages: Vec<Vec<Block>> = ranges
            .into_iter()
            .map(|(s, e)| self.blocks[s..e].to_vec())
            .collect();
        pages.remove(page);
        self.rebuild_from_pages(pages);
        true
    }

    pub fn move_page(&mut self, from: usize, to: usize) -> bool {
        let ranges = self.page_ranges();
        if from >= ranges.len() || to >= ranges.len() || from == to {
            return false;
        }
        let mut pages: Vec<Vec<Block>> = ranges
            .into_iter()
            .map(|(s, e)| self.blocks[s..e].to_vec())
            .collect();
        let item = pages.remove(from);
        pages.insert(to, item);
        self.rebuild_from_pages(pages);
        true
    }

    fn rebuild_from_pages(&mut self, pages: Vec<Vec<Block>>) {
        let mut flat = Vec::new();
        for (i, p) in pages.into_iter().enumerate() {
            if i > 0 {
                flat.push(Block::Slide);
            }
            flat.extend(p);
        }
        self.blocks = flat;
    }

    pub fn preset_block(kind: &str) -> Block {
        match kind {
            "cover" => Block::Cover {
                badge: "EXECUTIVE DECK".into(),
                title: "Headline Title Goes Here".into(),
                subtitle: "Concise supporting subtitle with clear impact".into(),
                meta: "Author Name | Date".into(),
            },
            "heading" => Block::Heading {
                level: 1,
                text: "Section Heading".into(),
            },
            "paragraph" => Block::Paragraph {
                text: "Clear, crisp executive narrative paragraph with **bold emphasis** where needed.".into(),
            },
            "bullets" => Block::Bullets {
                items: vec![
                    "First high-impact takeaway".into(),
                    "Second measurable result".into(),
                    "Third next step".into(),
                ],
            },
            "numbered" => Block::Numbered {
                items: vec![
                    "Define core milestone".into(),
                    "Ship production release".into(),
                    "Measure customer adoption".into(),
                ],
            },
            "kpi" => Block::Kpi {
                items: vec![
                    KpiItem { label: "Annual ARR".into(), value: "$2.4M".into(), delta: "+148% YoY".into(), tone: "up".into() },
                    KpiItem { label: "Gross Margin".into(), value: "94%".into(), delta: "+4.2 pts".into(), tone: "up".into() },
                    KpiItem { label: "Net Retention".into(), value: "138%".into(), delta: "Zero churn".into(), tone: "up".into() },
                    KpiItem { label: "Render Speed".into(), value: "3.1 ms".into(), delta: "290x faster".into(), tone: "up".into() },
                ],
            },
            "table" => Block::Table {
                fenced: true,
                align: "l,r,r".into(),
                rows: vec![
                    vec!["Item".into(), "Qty".into(), "Amount".into()],
                    vec!["Core Platform".into(), "1".into(), "$4,500.00".into()],
                    vec!["Advisory Retainer".into(), "1".into(), "$2,000.00".into()],
                ],
            },
            "chart" => Block::Chart {
                style: "bar".into(),
                title: "Quarterly Growth ($k)".into(),
                unit: "k".into(),
                bars: vec![
                    ChartBar { label: "Q1".into(), value: "420".into(), color: "#94A3B8".into() },
                    ChartBar { label: "Q2".into(), value: "780".into(), color: "#38BDF8".into() },
                    ChartBar { label: "Q3".into(), value: "1290".into(), color: "#2563EB".into() },
                    ChartBar { label: "Q4".into(), value: "2100".into(), color: "#059669".into() },
                ],
            },
            "callout" => Block::Callout {
                kind: "info".into(),
                title: "Key Takeaway".into(),
                text: "Highlight an executive decision, SLA guarantee, or payment note.".into(),
            },
            "invoice" => Block::Invoice {
                number: "INV-2026-042".into(),
                issued: "Dec 19, 2026".into(),
                due: "Jan 18, 2027".into(),
                currency: "$".into(),
                terms: "Net 30".into(),
                from: "Acme Studio LLC | billing@acme.dev".into(),
                to: "Client Corp | accounts@client.io".into(),
            },
            "totals" => Block::Totals {
                rows: vec![
                    TotalRow { label: "Subtotal".into(), amount: "$6,500.00".into() },
                    TotalRow { label: "Tax (0%)".into(), amount: "$0.00".into() },
                    TotalRow { label: "Total Due".into(), amount: "$6,500.00".into() },
                ],
            },
            "columns" => Block::Columns {
                left: "## Left Column\n- Key point one\n- Key point two".into(),
                right: "## Right Column\n- Outcome one\n- Outcome two".into(),
            },
            "code" => Block::Code {
                lang: "bash".into(),
                text: "rattledoc --pdf deck.rdoc deck.pdf".into(),
            },
            _ => Block::Paragraph {
                text: "New block".into(),
            },
        }
    }
}

fn split_kv(line: &str) -> Option<(&str, &str)> {
    let idx = line.find(':')?;
    let k = line[..idx].trim();
    if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return None;
    }
    Some((k, line[idx + 1..].trim()))
}

fn is_md_table_sep(line: &str) -> bool {
    let t = line.trim();
    if !t.starts_with('|') {
        return false;
    }
    let body = t.trim_matches('|');
    !body.is_empty()
        && body
            .split('|')
            .all(|seg| {
                let s = seg.trim();
                !s.is_empty() && s.bytes().all(|b| matches!(b, b'-' | b':' | b' ')) && s.contains('-')
            })
}

fn split_md_row(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| c.trim().to_string()).collect()
}

fn parse_numbered_prefix(tr: &str) -> Option<&str> {
    let bytes = tr.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_whitespace() {
        Some(tr[i + 2..].trim_start())
    } else {
        None
    }
}

fn parse_bullet_prefix(tr: &str) -> Option<&str> {
    if let Some(rest) = tr.strip_prefix("- ").or_else(|| tr.strip_prefix("* ")) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn parse_heading(tr: &str) -> Option<(u8, String)> {
    let hashes = tr.bytes().take_while(|&b| b == b'#').count();
    if (1..=3).contains(&hashes) {
        let rest = &tr[hashes..];
        if let Some(after) = rest.strip_prefix(' ') {
            return Some((hashes as u8, after.trim().to_string()));
        }
    }
    None
}

pub fn parse_rdoc(src: &str) -> RdocDoc {
    let normalized = src.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut doc = RdocDoc::default();
    let mut i = 0usize;

    if lines.first().map(|l| l.trim()) == Some("---") {
        i = 1;
        while i < lines.len() && lines[i].trim() != "---" {
            if let Some((k, v)) = split_kv(lines[i]) {
                doc.set_fm(k, v.to_string());
            }
            i += 1;
        }
        if i < lines.len() {
            i += 1;
        }
    }

    while i < lines.len() {
        let tr = lines[i].trim();
        if tr.is_empty() {
            i += 1;
            continue;
        }
        if tr == "===" {
            doc.blocks.push(Block::Slide);
            i += 1;
            continue;
        }

        if let Some(header) = tr.strip_prefix(":::") {
            let header = header.trim();
            let mut parts = header.split_whitespace();
            let kind = parts.next().unwrap_or("");
            let arg = parts.next().unwrap_or("");
            let mut body: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && lines[i].trim() != ":::" {
                body.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }

            match kind {
                "cover" => {
                    let (mut badge, mut title, mut subtitle, mut meta) =
                        (String::new(), String::new(), String::new(), String::new());
                    for bl in body {
                        if let Some((k, v)) = split_kv(bl) {
                            match k.to_ascii_lowercase().as_str() {
                                "badge" => badge = v.to_string(),
                                "title" => title = v.to_string(),
                                "subtitle" => subtitle = v.to_string(),
                                "meta" => meta = v.to_string(),
                                _ => {}
                            }
                        }
                    }
                    doc.blocks.push(Block::Cover { badge, title, subtitle, meta });
                }
                "kpi" => {
                    let items = body
                        .into_iter()
                        .filter(|l| !l.trim().is_empty())
                        .map(|l| {
                            let p: Vec<&str> = l.split('|').map(|s| s.trim()).collect();
                            KpiItem {
                                label: p.first().copied().unwrap_or("").to_string(),
                                value: p.get(1).copied().unwrap_or("").to_string(),
                                delta: p.get(2).copied().unwrap_or("").to_string(),
                                tone: p.get(3).copied().unwrap_or("neutral").to_string(),
                            }
                        })
                        .collect();
                    doc.blocks.push(Block::Kpi { items });
                }
                "chart" => {
                    let style = if arg.is_empty() { "bar".to_string() } else { arg.to_string() };
                    let (mut title, mut unit) = (String::new(), String::new());
                    let mut bars = Vec::new();
                    for bl in body {
                        if let Some((k, v)) = split_kv(bl) {
                            match k.to_ascii_lowercase().as_str() {
                                "title" => { title = v.to_string(); continue; }
                                "unit" => { unit = v.to_string(); continue; }
                                _ => {}
                            }
                        }
                        if bl.contains('|') {
                            let p: Vec<&str> = bl.split('|').map(|s| s.trim()).collect();
                            bars.push(ChartBar {
                                label: p.first().copied().unwrap_or("").to_string(),
                                value: p.get(1).copied().unwrap_or("0").to_string(),
                                color: p.get(2).copied().unwrap_or("#2563EB").to_string(),
                            });
                        }
                    }
                    doc.blocks.push(Block::Chart { style, title, unit, bars });
                }
                "callout" => {
                    let kind_s = if arg.is_empty() { "info".to_string() } else { arg.to_string() };
                    let mut title = String::new();
                    let mut tlines = Vec::new();
                    for bl in body {
                        if title.is_empty() {
                            if let Some((k, v)) = split_kv(bl) {
                                if k.eq_ignore_ascii_case("title") {
                                    title = v.to_string();
                                    continue;
                                }
                            }
                        }
                        tlines.push(bl);
                    }
                    doc.blocks.push(Block::Callout {
                        kind: kind_s,
                        title,
                        text: tlines.join("\n").trim().to_string(),
                    });
                }
                "invoice" => {
                    let (mut number, mut issued, mut due, mut currency, mut terms, mut from, mut to) = (
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                    );
                    for bl in body {
                        if let Some((k, v)) = split_kv(bl) {
                            match k.to_ascii_lowercase().as_str() {
                                "number" => number = v.to_string(),
                                "issued" => issued = v.to_string(),
                                "due" => due = v.to_string(),
                                "currency" => currency = v.to_string(),
                                "terms" => terms = v.to_string(),
                                "from" => from = v.to_string(),
                                "to" => to = v.to_string(),
                                _ => {}
                            }
                        }
                    }
                    doc.blocks.push(Block::Invoice {
                        number,
                        issued,
                        due,
                        currency,
                        terms,
                        from,
                        to,
                    });
                }
                "totals" => {
                    let rows = body
                        .into_iter()
                        .filter(|l| !l.trim().is_empty())
                        .map(|l| {
                            let p: Vec<&str> = l.split('|').map(|s| s.trim()).collect();
                            TotalRow {
                                label: p.first().copied().unwrap_or("").to_string(),
                                amount: p.get(1).copied().unwrap_or("").to_string(),
                            }
                        })
                        .collect();
                    doc.blocks.push(Block::Totals { rows });
                }
                "table" => {
                    let mut align = String::new();
                    let mut rows = Vec::new();
                    for bl in body {
                        if let Some((k, v)) = split_kv(bl) {
                            if k.eq_ignore_ascii_case("align") {
                                align = v.to_string();
                                continue;
                            }
                        }
                        if !bl.trim().is_empty() {
                            rows.push(bl.split('|').map(|s| s.trim().to_string()).collect());
                        }
                    }
                    doc.blocks.push(Block::Table {
                        fenced: true,
                        align,
                        rows,
                    });
                }
                "columns" => {
                    let split_pos = body
                        .iter()
                        .position(|l| matches!(l.trim(), ":::col" | "|||"));
                    let (left, right) = match split_pos {
                        Some(idx) => (
                            body[..idx].join("\n").trim().to_string(),
                            body[idx + 1..].join("\n").trim().to_string(),
                        ),
                        None => (body.join("\n").trim().to_string(), String::new()),
                    };
                    doc.blocks.push(Block::Columns { left, right });
                }
                _ => {
                    doc.blocks.push(Block::Raw {
                        text: format!(":::{header}\n{}\n:::", body.join("\n")),
                    });
                }
            }
            continue;
        }

        if let Some(rest) = tr.strip_prefix("```") {
            let lang = rest.trim().to_string();
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                body.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            doc.blocks.push(Block::Code {
                lang,
                text: body.join("\n"),
            });
            continue;
        }

        if let Some((level, text)) = parse_heading(tr) {
            doc.blocks.push(Block::Heading { level, text });
            i += 1;
            continue;
        }

        if tr.starts_with('|') && i + 1 < lines.len() && is_md_table_sep(lines[i + 1]) {
            let head = split_md_row(lines[i]);
            let sep = split_md_row(lines[i + 1]);
            let align = sep
                .iter()
                .map(|c| {
                    if c.starts_with(':') && c.ends_with(':') {
                        "c"
                    } else if c.ends_with(':') {
                        "r"
                    } else {
                        "l"
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            i += 2;
            let mut rows = vec![head];
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(split_md_row(lines[i]));
                i += 1;
            }
            doc.blocks.push(Block::Table {
                fenced: false,
                align,
                rows,
            });
            continue;
        }

        if parse_bullet_prefix(tr).is_some() {
            let mut items = Vec::new();
            while i < lines.len() {
                if let Some(it) = parse_bullet_prefix(lines[i].trim()) {
                    items.push(it.to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            doc.blocks.push(Block::Bullets { items });
            continue;
        }

        if parse_numbered_prefix(tr).is_some() {
            let mut items = Vec::new();
            while i < lines.len() {
                if let Some(it) = parse_numbered_prefix(lines[i].trim()) {
                    items.push(it.to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            doc.blocks.push(Block::Numbered { items });
            continue;
        }

        let mut para = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim();
            if t.is_empty()
                || t == "==="
                || t.starts_with(":::")
                || t.starts_with("```")
                || parse_heading(t).is_some()
                || parse_bullet_prefix(t).is_some()
                || parse_numbered_prefix(t).is_some()
                || t.starts_with('|')
            {
                break;
            }
            para.push(lines[i]);
            i += 1;
        }
        doc.blocks.push(Block::Paragraph {
            text: para.join("\n"),
        });
    }

    doc
}

pub fn serialize_rdoc(doc: &RdocDoc) -> String {
    let mut out: Vec<String> = Vec::new();
    if !doc.fm.is_empty() {
        out.push("---".into());
        let mut emitted = Vec::new();
        for k in &doc.fm_order {
            if let Some(v) = doc.fm.get(k) {
                out.push(format!("{k}: {v}"));
                emitted.push(k.as_str());
            }
        }
        for (k, v) in &doc.fm {
            if !emitted.contains(&k.as_str()) {
                out.push(format!("{k}: {v}"));
            }
        }
        out.push("---".into());
        out.push(String::new());
    }

    for b in &doc.blocks {
        match b {
            Block::Slide => {
                out.push("===".into());
                out.push(String::new());
            }
            Block::Cover { badge, title, subtitle, meta } => {
                out.push(":::cover".into());
                if !badge.is_empty() { out.push(format!("badge: {badge}")); }
                if !title.is_empty() { out.push(format!("title: {title}")); }
                if !subtitle.is_empty() { out.push(format!("subtitle: {subtitle}")); }
                if !meta.is_empty() { out.push(format!("meta: {meta}")); }
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Heading { level, text } => {
                let hashes = "#".repeat((*level).clamp(1, 3) as usize);
                out.push(format!("{hashes} {text}"));
                out.push(String::new());
            }
            Block::Paragraph { text } => {
                out.push(text.clone());
                out.push(String::new());
            }
            Block::Bullets { items } => {
                for it in items {
                    out.push(format!("- {it}"));
                }
                out.push(String::new());
            }
            Block::Numbered { items } => {
                for (idx, it) in items.iter().enumerate() {
                    out.push(format!("{}. {it}", idx + 1));
                }
                out.push(String::new());
            }
            Block::Kpi { items } => {
                out.push(":::kpi".into());
                for it in items {
                    let tone = if it.tone.is_empty() { "neutral" } else { &it.tone };
                    out.push(format!("{} | {} | {} | {}", it.label, it.value, it.delta, tone));
                }
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Table { fenced, align, rows } => {
                let fallback = vec![vec!["Column 1".to_string(), "Column 2".to_string()]];
                let rows = if rows.is_empty() { &fallback } else { rows };
                let cols = rows[0].len().max(1);
                if *fenced {
                    out.push(":::table".into());
                    if !align.is_empty() {
                        out.push(format!("align: {align}"));
                    }
                    for r in rows {
                        let line = (0..cols)
                            .map(|ci| r.get(ci).map(|s| s.as_str()).unwrap_or(""))
                            .collect::<Vec<_>>()
                            .join(" | ");
                        out.push(line);
                    }
                    out.push(":::".into());
                    out.push(String::new());
                } else {
                    let als: Vec<&str> = align.split(',').collect();
                    let sep = (0..cols)
                        .map(|ci| match als.get(ci).copied() {
                            Some("r") => "---:",
                            Some("c") => ":---:",
                            _ => "---",
                        })
                        .collect::<Vec<_>>()
                        .join(" | ");
                    out.push(format!("| {} |", rows[0].join(" | ")));
                    out.push(format!("| {sep} |"));
                    for r in &rows[1..] {
                        let line = (0..cols)
                            .map(|ci| r.get(ci).map(|s| s.as_str()).unwrap_or(""))
                            .collect::<Vec<_>>()
                            .join(" | ");
                        out.push(format!("| {line} |"));
                    }
                    out.push(String::new());
                }
            }
            Block::Chart { style, title, unit, bars } => {
                let st = if style.is_empty() { "bar" } else { style };
                out.push(format!(":::chart {st}"));
                if !title.is_empty() { out.push(format!("title: {title}")); }
                if !unit.is_empty() { out.push(format!("unit: {unit}")); }
                for bar in bars {
                    let col = if bar.color.is_empty() { "#2563EB" } else { &bar.color };
                    out.push(format!("{} | {} | {}", bar.label, bar.value, col));
                }
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Callout { kind, title, text } => {
                let k = if kind.is_empty() { "info" } else { kind };
                out.push(format!(":::callout {k}"));
                if !title.is_empty() { out.push(format!("title: {title}")); }
                if !text.is_empty() { out.push(text.clone()); }
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Invoice { number, issued, due, currency, terms, from, to } => {
                out.push(":::invoice".into());
                if !number.is_empty() { out.push(format!("number: {number}")); }
                if !issued.is_empty() { out.push(format!("issued: {issued}")); }
                if !due.is_empty() { out.push(format!("due: {due}")); }
                if !currency.is_empty() { out.push(format!("currency: {currency}")); }
                if !terms.is_empty() { out.push(format!("terms: {terms}")); }
                if !from.is_empty() { out.push(format!("from: {from}")); }
                if !to.is_empty() { out.push(format!("to: {to}")); }
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Totals { rows } => {
                out.push(":::totals".into());
                for r in rows {
                    out.push(format!("{} | {}", r.label, r.amount));
                }
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Columns { left, right } => {
                out.push(":::columns 2".into());
                out.push(left.clone());
                out.push(":::col".into());
                out.push(right.clone());
                out.push(":::".into());
                out.push(String::new());
            }
            Block::Code { lang, text } => {
                out.push(format!("```{lang}"));
                out.push(text.clone());
                out.push("```".into());
                out.push(String::new());
            }
            Block::Raw { text } => {
                out.push(text.clone());
                out.push(String::new());
            }
        }
    }

    let mut s = out.join("\n");
    while s.ends_with('\n') {
        s.pop();
    }
    s.push('\n');
    s
}

/// 1-click global currency switcher across an entire `.rdoc` source string (`$`, `₹`, `€`, `£`).
pub fn switch_currency_in_rdoc(src: &str, sym: &str, code: &str) -> String {
    let mut out = String::with_capacity(src.len() + 32);
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let prefixes = ["Rs. ", "Rs.", "EUR ", "GBP ", "JPY ", "₹", "€", "£", "¥", "$"];
    let codes = ["(USD)", "(INR)", "(EUR)", "(GBP)", "(JPY)"];

    while i < bytes.len() {
        let rem = &src[i..];
        let mut matched_code = false;
        for c in &codes {
            if rem.starts_with(c) {
                out.push('(');
                out.push_str(code);
                out.push(')');
                i += c.len();
                matched_code = true;
                break;
            }
        }
        if matched_code {
            continue;
        }
        if rem.starts_with("currency:") {
            let line_end = rem.find('\n').unwrap_or(rem.len());
            out.push_str("currency: ");
            out.push_str(sym.trim());
            i += line_end;
            continue;
        }
        let mut matched_pref = false;
        for p in &prefixes {
            if let Some(after) = rem.strip_prefix(p) {
                if after.as_bytes().first().is_some_and(|b| b.is_ascii_digit()) {
                    out.push_str(sym);
                    i += p.len();
                    matched_pref = true;
                    break;
                }
            }
        }
        if matched_pref {
            continue;
        }
        let ch = rem.chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn parse_money(s: &str) -> Option<f64> {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    cleaned.parse::<f64>().ok()
}

fn format_money(prefix: &str, val: f64) -> String {
    let neg = val < 0.0;
    let abs = val.abs();
    let whole = abs.floor() as u64;
    let cents = ((abs - whole as f64) * 100.0).round() as u64;
    let whole_s = whole.to_string();
    let mut with_commas = String::new();
    for (idx, ch) in whole_s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(ch);
    }
    let formatted_whole: String = with_commas.chars().rev().collect();
    if neg {
        format!("-{prefix}{formatted_whole}.{cents:02}")
    } else {
        format!("{prefix}{formatted_whole}.{cents:02}")
    }
}

/// Auto-sum the first data table's rightmost column into an Invoice Totals block.
pub fn auto_sum_totals(doc: &mut RdocDoc, totals_idx: usize) -> Option<String> {
    let mut sum = 0.0f64;
    let mut prefix = "$".to_string();
    let mut found_table = false;

    for b in &doc.blocks {
        if let Block::Table { rows, .. } = b {
            if rows.len() > 1 {
                found_table = true;
                for r in &rows[1..] {
                    if let Some(cell) = r.last() {
                        let t = cell.trim();
                        for p in ["Rs. ", "EUR ", "GBP ", "JPY ", "₹", "€", "£", "¥", "$"] {
                            if t.starts_with(p) {
                                prefix = p.to_string();
                                break;
                            }
                        }
                        if let Some(n) = parse_money(t) {
                            sum += n;
                        }
                    }
                }
                break;
            }
        }
    }

    if !found_table {
        return None;
    }

    if let Some(Block::Totals { rows }) = doc.blocks.get_mut(totals_idx) {
        let len = rows.len();
        let mut net = sum;
        for (idx, r) in rows.iter_mut().enumerate() {
            if idx == 0 {
                r.amount = format_money(&prefix, sum);
            } else if idx + 1 == len {
                r.amount = format_money(&prefix, net);
            } else if let Some(adj) = parse_money(&r.amount) {
                net += adj;
            }
        }
        return Some(format_money(&prefix, net));
    }
    None
}
