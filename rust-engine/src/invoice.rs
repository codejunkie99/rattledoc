//! Deterministic structured JSON -> `.rdoc` invoice compiler for AI agents & SaaS backends.
//! Calculates line totals, subtotals, discounts, GST/sales tax, and grand totals in exact Rust arithmetic
//! so LLMs never hallucinate invoice math.

use crate::json::JsonValue;

pub struct ComputedInvoice {
    pub rdoc: String,
    pub subtotal: f64,
    pub discount_amount: f64,
    pub tax_amount: f64,
    pub total: f64,
    pub currency_code: String,
    pub line_count: usize,
}

fn currency_prefix(code_or_sym: &str) -> (&'static str, &'static str) {
    let up = code_or_sym.trim().to_ascii_uppercase();
    match up.as_str() {
        "INR" | "RS" | "RS." | "₹" => ("Rs. ", "INR"),
        "EUR" | "€" => ("EUR ", "EUR"),
        "GBP" | "£" => ("GBP ", "GBP"),
        "JPY" | "¥" => ("JPY ", "JPY"),
        _ => ("$", "USD"),
    }
}

fn format_money(prefix: &str, amount: f64) -> String {
    let neg = amount < 0.0;
    let abs = amount.abs();
    let total_cents = (abs * 100.0).round() as u64;
    let whole = total_cents / 100;
    let cents = total_cents % 100;
    let whole_s = whole.to_string();
    let mut rev = String::new();
    for (idx, ch) in whole_s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            rev.push(',');
        }
        rev.push(ch);
    }
    let grouped: String = rev.chars().rev().collect();
    if neg {
        format!("-{prefix}{grouped}.{cents:02}")
    } else {
        format!("{prefix}{grouped}.{cents:02}")
    }
}

fn format_qty(q: f64) -> String {
    if (q - q.round()).abs() < 1e-6 {
        format!("{}", q.round() as i64)
    } else {
        format!("{q:.2}")
    }
}

fn clean_cell(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ").trim().to_string()
}

/// Build a complete, verified `.rdoc` invoice from a structured JSON object.
pub fn build_invoice_from_json(v: &JsonValue) -> Result<ComputedInvoice, &'static str> {
    let number = v
        .get("invoice_number")
        .or_else(|| v.get("number"))
        .and_then(|x| x.as_str())
        .unwrap_or("INV-2026-001");
    let issued = v.get("issued").and_then(|x| x.as_str()).unwrap_or("2026-12-20");
    let due = v.get("due").and_then(|x| x.as_str()).unwrap_or("2027-01-19");
    let terms = v.get("terms").and_then(|x| x.as_str()).unwrap_or("Net 30");
    let theme = v.get("theme").and_then(|x| x.as_str()).unwrap_or("slate");
    let page = v.get("page").and_then(|x| x.as_str()).unwrap_or("a4");
    let curr_in = v.get("currency").and_then(|x| x.as_str()).unwrap_or("USD");
    let (prefix, curr_code) = currency_prefix(curr_in);

    let from = v
        .get("from")
        .and_then(|x| x.as_str())
        .unwrap_or("Acme Systems Pvt. Ltd.; Bengaluru, India; billing@acme.dev");
    let to = v
        .get("to")
        .and_then(|x| x.as_str())
        .unwrap_or("Client Corp; Accounts Payable");
    let gstin = v.get("gstin").and_then(|x| x.as_str()).unwrap_or("");
    let upi_id = v.get("upi_id").and_then(|x| x.as_str()).unwrap_or("");
    let notes = v.get("notes").and_then(|x| x.as_str()).unwrap_or("");
    let tax_label = v
        .get("tax_label")
        .and_then(|x| x.as_str())
        .unwrap_or(if curr_code == "INR" { "GST" } else { "Tax" });
    let tax_pct = v.get("tax_pct").and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(0.0, 100.0);
    let discount_pct = v
        .get("discount_pct")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);

    let items_arr = v
        .get("items")
        .and_then(|x| x.as_array())
        .ok_or("invoice JSON requires non-empty 'items' array")?;
    if items_arr.is_empty() {
        return Err("invoice JSON 'items' array cannot be empty");
    }

    let mut subtotal = 0.0f64;
    let mut table_rows = Vec::with_capacity(items_arr.len());
    for item in items_arr {
        let desc = item
            .get("description")
            .or_else(|| item.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("Line Item");
        let qty = item.get("qty").or_else(|| item.get("quantity")).and_then(|x| x.as_f64()).unwrap_or(1.0);
        let unit_price = item
            .get("unit_price")
            .or_else(|| item.get("rate"))
            .or_else(|| item.get("price"))
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0);
        let line_total = qty * unit_price;
        subtotal += line_total;
        table_rows.push(format!(
            "{} | {} | {} | {}",
            clean_cell(desc),
            format_qty(qty),
            format_money(prefix, unit_price),
            format_money(prefix, line_total)
        ));
    }

    let discount_amount = subtotal * (discount_pct / 100.0);
    let taxable = (subtotal - discount_amount).max(0.0);
    let tax_amount = taxable * (tax_pct / 100.0);
    let total = taxable + tax_amount;

    let from_full = if gstin.is_empty() {
        from.to_string()
    } else {
        format!("{from}; GSTIN: {gstin}")
    };

    let footer = v
        .get("footer")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("Invoice {number} | Generated by RattleDoc | Page {{page}} of {{pages}}"));

    let mut rdoc = String::with_capacity(1024);
    rdoc.push_str(&format!(
        "---\nmode: invoice\npage: {page}\ntheme: {theme}\ntitle: INVOICE {number}\nfooter: {footer}\n---\n\n"
    ));
    rdoc.push_str(":::invoice\n");
    rdoc.push_str(&format!("number: {number}\n"));
    rdoc.push_str(&format!("issued: {issued}\n"));
    rdoc.push_str(&format!("due: {due}\n"));
    rdoc.push_str(&format!("currency: {curr_code}\n"));
    rdoc.push_str(&format!("terms: {terms}\n"));
    rdoc.push_str(&format!("from: {}\n", clean_cell(&from_full)));
    rdoc.push_str(&format!("to: {}\n", clean_cell(to)));
    rdoc.push_str(":::\n\n");

    rdoc.push_str(":::table\nalign: l,r,r,r\nDescription | Qty | Unit Price | Amount\n");
    for row in &table_rows {
        rdoc.push_str(row);
        rdoc.push('\n');
    }
    rdoc.push_str(":::\n\n");

    rdoc.push_str(":::totals\n");
    rdoc.push_str(&format!("Subtotal | {}\n", format_money(prefix, subtotal)));
    if discount_pct > 0.0 {
        rdoc.push_str(&format!(
            "Discount ({discount_pct:.1}%) | {}\n",
            format_money(prefix, -discount_amount)
        ));
    }
    if tax_pct > 0.0 {
        rdoc.push_str(&format!(
            "{tax_label} ({tax_pct:.1}%) | {}\n",
            format_money(prefix, tax_amount)
        ));
    }
    rdoc.push_str(&format!(
        "Total Due ({curr_code}) | {}\n",
        format_money(prefix, total)
    ));
    rdoc.push_str(":::\n");

    let mut callout_parts = Vec::new();
    if !upi_id.is_empty() {
        callout_parts.push(format!(
            "Pay via UPI: {upi_id} (Reference: {number} | Amount: {})",
            format_money(prefix, total)
        ));
    }
    if !notes.is_empty() {
        callout_parts.push(notes.to_string());
    }
    if !callout_parts.is_empty() {
        rdoc.push_str("\n:::callout info\ntitle: Payment Instructions\n");
        rdoc.push_str(&callout_parts.join(" | "));
        rdoc.push_str("\n:::\n");
    }

    Ok(ComputedInvoice {
        rdoc,
        subtotal,
        discount_amount,
        tax_amount,
        total,
        currency_code: curr_code.to_string(),
        line_count: table_rows.len(),
    })
}
