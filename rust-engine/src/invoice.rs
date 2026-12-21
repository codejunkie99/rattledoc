//! Deterministic structured JSON -> `.rdoc` compilers for AI agents, billing, and fintech:
//! 1. `build_invoice_from_json`: Exact `i128` fixed-point Indian GST (CGST+SGST / IGST, HSN/SAC,
//!    GSTIN, Indian lakh/crore formatting, native `₹`, amount in words, automatic scannable UPI
//!    payment QR, authorized signatory, watermark) + Credit Notes + international USD/EUR/GBP/JPY.
//! 2. `build_statement_from_json`: Account / Billing Statement with exact `i128` running ledger
//!    balances, opening/closing totals, credits/debits, and KPI summary cards.
//! 3. `build_report_from_json`: Executive / Board Report JSON compiler supporting KPIs, sections,
//!    tables, bar/hbar/line/pie charts, progress bars, timelines, callouts, images, QR & signatures.

use crate::json::JsonValue;
use crate::pdfa_facturx::{generate_facturx_xml, FacturxInvoiceData, FacturxLine};
use std::collections::BTreeMap;

pub struct ComputedInvoice {
    pub rdoc: String,
    pub subtotal: f64,
    pub discount_amount: f64,
    pub tax_amount: f64,
    pub total: f64,
    pub currency_code: String,
    pub line_count: usize,
    pub is_credit_note: bool,
    pub facturx_xml: Option<String>,
}

pub struct ComputedStatement {
    pub rdoc: String,
    pub opening_balance: f64,
    pub total_debits: f64,
    pub total_credits: f64,
    pub closing_balance: f64,
    pub currency_code: String,
    pub tx_count: usize,
}

pub struct ComputedReport {
    pub rdoc: String,
    pub title: String,
    pub section_count: usize,
}

/// Exact half-up integer division for signed fixed-point arithmetic (`den > 0`).
fn div_round_half_up(num: i128, den: i128) -> i128 {
    if num >= 0 {
        (num + den / 2) / den
    } else {
        -((-num + den / 2) / den)
    }
}

/// Converts a JSON float into exact integer minor units (cents/paise).
fn to_cents(val: f64) -> i128 {
    if !val.is_finite() {
        return 0;
    }
    (val * 100.0).round() as i128
}

/// Converts a JSON float into 1/10,000th units for exact `qty * unit_price` and percentage math.
fn to_ten_thousandths(val: f64) -> i128 {
    if !val.is_finite() {
        return 0;
    }
    (val * 10_000.0).round() as i128
}

fn cents_to_f64(c: i128) -> f64 {
    (c as f64) / 100.0
}

fn currency_prefix(code_or_sym: &str) -> (&'static str, &'static str) {
    let up = code_or_sym.trim().to_ascii_uppercase();
    match up.as_str() {
        "INR" | "RS" | "RS." | "₹" => ("₹", "INR"),
        "EUR" | "€" => ("€", "EUR"),
        "GBP" | "£" => ("£", "GBP"),
        "JPY" | "¥" => ("¥", "JPY"),
        _ => ("$", "USD"),
    }
}

fn group_digits(whole_s: &str, curr_code: &str) -> String {
    if curr_code == "INR" && whole_s.len() > 3 {
        let split = whole_s.len() - 3;
        let last3 = &whole_s[split..];
        let rest = &whole_s[..split];
        let mut rev = String::new();
        for (idx, ch) in rest.chars().rev().enumerate() {
            if idx > 0 && idx % 2 == 0 {
                rev.push(',');
            }
            rev.push(ch);
        }
        let head: String = rev.chars().rev().collect();
        format!("{head},{last3}")
    } else {
        let mut rev = String::new();
        for (idx, ch) in whole_s.chars().rev().enumerate() {
            if idx > 0 && idx % 3 == 0 {
                rev.push(',');
            }
            rev.push(ch);
        }
        rev.chars().rev().collect()
    }
}

/// Formats exact integer minor units (`cents: i128`) using Indian lakh/crore grouping
/// (`1,51,335.00`) for INR and 3-digit grouping otherwise. Zero IEEE-754 drift.
fn format_money_cents(prefix: &str, curr_code: &str, cents: i128) -> String {
    let neg = cents < 0;
    let abs_cents = cents.unsigned_abs();
    let whole = abs_cents / 100;
    let rem = abs_cents % 100;
    let grouped = group_digits(&whole.to_string(), curr_code);
    if neg {
        format!("-{prefix}{grouped}.{rem:02}")
    } else {
        format!("{prefix}{grouped}.{rem:02}")
    }
}

/// Formats unit prices from 1/10,000ths (`p4`): uses 2 decimals for standard prices (`$12.50`)
/// and preserves 3-4 decimals when sub-cent (`$0.3333`) so `qty * unit_price` always multiplies out cleanly.
fn format_unit_price_p4(prefix: &str, curr_code: &str, p4: i128) -> String {
    if p4 % 100 == 0 {
        return format_money_cents(prefix, curr_code, p4 / 100);
    }
    let neg = p4 < 0;
    let abs_p4 = p4.unsigned_abs();
    let whole = abs_p4 / 10_000;
    let frac4 = abs_p4 % 10_000;
    let grouped = group_digits(&whole.to_string(), curr_code);
    let frac_raw = format!("{frac4:04}");
    let frac_trimmed = frac_raw.trim_end_matches('0');
    let frac = if frac_trimmed.len() < 2 {
        &frac_raw[..2]
    } else {
        frac_trimmed
    };
    if neg {
        format!("-{prefix}{grouped}.{frac}")
    } else {
        format!("{prefix}{grouped}.{frac}")
    }
}

/// Formats tax/discount rates without rounding away legal precision (e.g., `8.875%`, `18%`, `9%`, `2.5%`).
fn format_rate_pct(pct: f64) -> String {
    let scaled = (pct * 10_000.0).round() as i64;
    let whole = scaled / 10_000;
    let frac = (scaled % 10_000).unsigned_abs();
    if frac == 0 {
        format!("{whole}")
    } else {
        let s = format!("{frac:04}");
        format!("{whole}.{}", s.trim_end_matches('0'))
    }
}

fn words_under_100(n: u64) -> String {
    const ONES: &[&str] = &[
        "", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
        "Eleven", "Twelve", "Thirteen", "Fourteen", "Fifteen", "Sixteen", "Seventeen",
        "Eighteen", "Nineteen",
    ];
    const TENS: &[&str] = &[
        "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety",
    ];
    if n < 20 {
        ONES[n as usize].to_string()
    } else {
        let t = TENS[(n / 10) as usize];
        let o = ONES[(n % 10) as usize];
        if o.is_empty() { t.to_string() } else { format!("{t} {o}") }
    }
}

fn words_under_1000(n: u64) -> String {
    if n < 100 {
        words_under_100(n)
    } else {
        let h = n / 100;
        let rem = n % 100;
        if rem == 0 {
            format!("{} Hundred", words_under_100(h))
        } else {
            format!("{} Hundred {}", words_under_100(h), words_under_100(rem))
        }
    }
}

/// Converts exact integer INR paise into Indian GST legal wording (Rupees / Crore / Lakh / Thousand / Paise).
fn amount_in_words_inr_cents(cents: i128) -> String {
    let neg = cents < 0;
    let total_paise = cents.unsigned_abs() as u64;
    let rupees = total_paise / 100;
    let paise = total_paise % 100;
    let mut parts = Vec::new();
    let crore = rupees / 10_000_000;
    let lakh = (rupees / 100_000) % 100;
    let thousand = (rupees / 1_000) % 100;
    let rem = rupees % 1_000;
    if crore > 0 { parts.push(format!("{} Crore", words_under_1000(crore))); }
    if lakh > 0 { parts.push(format!("{} Lakh", words_under_100(lakh))); }
    if thousand > 0 { parts.push(format!("{} Thousand", words_under_100(thousand))); }
    if rem > 0 || parts.is_empty() {
        parts.push(if rupees == 0 { "Zero".to_string() } else { words_under_1000(rem) });
    }
    let mut out = if neg {
        format!("Indian Rupees Credit of {} ", parts.join(" "))
    } else {
        format!("Indian Rupees {} ", parts.join(" "))
    };
    if paise > 0 {
        out.push_str(&format!("and {} Paise ", words_under_100(paise)));
    }
    out.push_str("Only");
    out
}

fn url_encode_upi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'@' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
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

/// Build a complete, compliant `.rdoc` invoice (or Credit Note / India GST IRP e-Invoice / EU Factur-X)
/// from a structured JSON object using exact `i128` fixed-point integer arithmetic.
pub fn build_invoice_from_json(v: &JsonValue) -> Result<ComputedInvoice, &'static str> {
    let number = v
        .get("invoice_number")
        .or_else(|| v.get("number"))
        .and_then(|x| x.as_str())
        .unwrap_or("INV-2026-001");
    let doc_type = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
    let issued = v
        .get("issued")
        .or_else(|| v.get("date"))
        .and_then(|x| x.as_str())
        .unwrap_or("2026-12-21");
    let explicit_due = v.get("due").or_else(|| v.get("due_date")).and_then(|x| x.as_str());
    let explicit_terms = v.get("terms").and_then(|x| x.as_str());
    let theme = v.get("theme").and_then(|x| x.as_str()).unwrap_or("slate");
    let page = v.get("page").and_then(|x| x.as_str()).unwrap_or("a4");
    let curr_in = v.get("currency").and_then(|x| x.as_str()).unwrap_or("USD");
    let (prefix, curr_code) = currency_prefix(curr_in);

    // Support both flat `from`/`to` strings AND structured `seller`/`buyer` JSON objects
    let seller_obj = v.get("seller");
    let buyer_obj = v.get("buyer");
    let from_owned: String = if let Some(s) = v.get("from").and_then(|x| x.as_str()) {
        s.to_string()
    } else if let Some(so) = seller_obj {
        let mut parts = Vec::new();
        if let Some(n) = so.get("name").and_then(|x| x.as_str()) { parts.push(n.to_string()); }
        if let Some(a) = so.get("address").and_then(|x| x.as_str()) { parts.push(a.to_string()); }
        if let Some(e) = so.get("email").and_then(|x| x.as_str()) { parts.push(e.to_string()); }
        if parts.is_empty() { "Acme Corp; San Francisco, CA".to_string() } else { parts.join("; ") }
    } else {
        "Acme Corp; San Francisco, CA; billing@acme.dev".to_string()
    };
    let to_owned: String = if let Some(s) = v.get("to").and_then(|x| x.as_str()) {
        s.to_string()
    } else if let Some(bo) = buyer_obj {
        let mut parts = Vec::new();
        if let Some(n) = bo.get("name").and_then(|x| x.as_str()) { parts.push(n.to_string()); }
        if let Some(a) = bo.get("address").and_then(|x| x.as_str()) { parts.push(a.to_string()); }
        if let Some(e) = bo.get("email").and_then(|x| x.as_str()) { parts.push(e.to_string()); }
        if parts.is_empty() { "Client Corp; Accounts Payable".to_string() } else { parts.join("; ") }
    } else {
        "Client Corp; Accounts Payable".to_string()
    };
    let from = from_owned.as_str();
    let to = to_owned.as_str();

    let gstin = v
        .get("gstin")
        .or_else(|| seller_obj.and_then(|s| s.get("gstin").or_else(|| s.get("vat_id"))))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let buyer_gstin = v
        .get("buyer_gstin")
        .or_else(|| buyer_obj.and_then(|b| b.get("gstin").or_else(|| b.get("vat_id"))))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let seller_country = v
        .get("seller_country")
        .or_else(|| seller_obj.and_then(|s| s.get("country")))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let buyer_country = v
        .get("buyer_country")
        .or_else(|| buyer_obj.and_then(|b| b.get("country")))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let place_of_supply = v.get("place_of_supply").and_then(|x| x.as_str()).unwrap_or("");
    let state_code = v.get("state_code").and_then(|x| x.as_str()).unwrap_or("");
    let gst_mode = v.get("gst_mode").and_then(|x| x.as_str()).unwrap_or("");
    let upi_id = v
        .get("upi_id")
        .or_else(|| seller_obj.and_then(|s| s.get("upi_id")))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let bank_details = v.get("bank_details").and_then(|x| x.as_str()).unwrap_or("");
    let notes = v.get("notes").and_then(|x| x.as_str()).unwrap_or("");
    let watermark = v.get("watermark").and_then(|x| x.as_str()).unwrap_or("");
    let signatory = v
        .get("signatory")
        .and_then(|x| x.as_str().or_else(|| x.get("name").and_then(|n| n.as_str())))
        .unwrap_or("");

    // India GST IRP / NIC e-Invoice compliance fields
    let irn = v.get("irn").and_then(|x| x.as_str()).unwrap_or("");
    let ack_no = v.get("ack_no").and_then(|x| x.as_str()).unwrap_or("");
    let ack_date = v.get("ack_date").and_then(|x| x.as_str()).unwrap_or("");
    let signed_qr = v.get("signed_qr").and_then(|x| x.as_str()).unwrap_or("");
    let supply_type = v.get("supply_type").and_then(|x| x.as_str()).unwrap_or("");
    let eway_bill_no = v.get("eway_bill_no").and_then(|x| x.as_str()).unwrap_or("");
    let vehicle_no = v.get("vehicle_no").and_then(|x| x.as_str()).unwrap_or("");
    let reverse_charge = v
        .get("reverse_charge")
        .and_then(|x| x.as_bool().or_else(|| x.as_str().map(|s| s.eq_ignore_ascii_case("yes") || s.eq_ignore_ascii_case("y"))))
        .unwrap_or(false);
    let show_hsn_summary = v.get("hsn_summary").and_then(|x| x.as_bool()).unwrap_or(!irn.is_empty());
    let want_facturx = v
        .get("facturx")
        .or_else(|| v.get("zugferd"))
        .and_then(|x| x.as_bool())
        .unwrap_or(false);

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
    let tds_pct = v.get("tds_pct").and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(0.0, 100.0);
    let tcs_pct = v.get("tcs_pct").and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(0.0, 100.0);

    let items_arr = v
        .get("items")
        .and_then(|x| x.as_array())
        .ok_or("invoice JSON requires non-empty 'items' array")?;
    if items_arr.is_empty() {
        return Err("invoice JSON 'items' array cannot be empty");
    }

    let has_hsn = items_arr.iter().any(|it| {
        it.get("sku")
            .or_else(|| it.get("code"))
            .or_else(|| it.get("hsn"))
            .or_else(|| it.get("sac"))
            .and_then(|x| x.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    });

    let mut subtotal_cents: i128 = 0;
    let mut table_rows = Vec::with_capacity(items_arr.len());
    let mut hsn_buckets: BTreeMap<String, i128> = BTreeMap::new();
    let mut fx_lines: Vec<FacturxLine> = Vec::with_capacity(items_arr.len());

    for (idx, item) in items_arr.iter().enumerate() {
        let desc = item
            .get("description")
            .or_else(|| item.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("Line Item");
        let hsn = item
            .get("sku")
            .or_else(|| item.get("code"))
            .or_else(|| item.get("hsn"))
            .or_else(|| it_get_sac(item))
            .and_then(|x| x.as_str())
            .unwrap_or("—");
        let qty = item.get("qty").or_else(|| item.get("quantity")).and_then(|x| x.as_f64()).unwrap_or(1.0);
        let unit_price = item
            .get("unit_price")
            .or_else(|| item.get("rate"))
            .or_else(|| item.get("price"))
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0);
        // Exact i128 fixed-point product: (qty * 10^4) * (unit_price * 10^4) / 10^6 -> exact cents
        let q4 = to_ten_thousandths(qty);
        let p4 = to_ten_thousandths(unit_price);
        let line_cents = div_round_half_up(q4 * p4, 1_000_000);
        subtotal_cents += line_cents;
        if has_hsn {
            let hkey = hsn.trim().to_string();
            *hsn_buckets.entry(hkey).or_insert(0) += line_cents;
            table_rows.push(format!(
                "{} | {} | {} | {} | {}",
                clean_cell(desc),
                clean_cell(hsn),
                format_qty(qty),
                format_unit_price_p4(prefix, curr_code, p4),
                format_money_cents(prefix, curr_code, line_cents)
            ));
        } else {
            table_rows.push(format!(
                "{} | {} | {} | {}",
                clean_cell(desc),
                format_qty(qty),
                format_unit_price_p4(prefix, curr_code, p4),
                format_money_cents(prefix, curr_code, line_cents)
            ));
        }
        fx_lines.push(FacturxLine {
            id: idx + 1,
            description: desc.to_string(),
            hsn_or_sku: hsn.to_string(),
            qty: format_qty(qty),
            unit_price: format!("{:.2}", (p4 as f64) / 10_000.0),
            line_total: format!("{:.2}", cents_to_f64(line_cents)),
        });
    }

    let split_intra_gst = tax_pct > 0.0
        && (gst_mode.eq_ignore_ascii_case("intra")
            || (curr_code == "INR"
                && gst_mode.is_empty()
                && !gstin.is_empty()
                && !buyer_gstin.is_empty()
                && gstin.len() >= 2
                && buyer_gstin.len() >= 2
                && gstin[..2].eq_ignore_ascii_case(&buyer_gstin[..2])));

    // Exact i128 percentage math: for intra-state GST, compute CGST and SGST independently at tax_pct/2
    // so CGST == SGST ALWAYS and Subtotal - Discount + CGST + SGST == Total to the exact paisa.
    let disc_bps = to_ten_thousandths(discount_pct);
    let discount_cents = div_round_half_up(subtotal_cents * disc_bps, 1_000_000);
    let taxable_cents = subtotal_cents - discount_cents;
    let (cgst_cents, sgst_cents, tax_cents) = if split_intra_gst {
        let half_bps = to_ten_thousandths(tax_pct * 0.5);
        let half_tax = div_round_half_up(taxable_cents * half_bps, 1_000_000);
        (half_tax, half_tax, half_tax + half_tax)
    } else {
        let tax_bps = to_ten_thousandths(tax_pct);
        let t = div_round_half_up(taxable_cents * tax_bps, 1_000_000);
        (0, 0, t)
    };
    let tds_cents = if tds_pct > 0.0 {
        div_round_half_up(taxable_cents * to_ten_thousandths(tds_pct), 1_000_000)
    } else {
        0
    };
    let tcs_cents = if tcs_pct > 0.0 {
        div_round_half_up((taxable_cents + tax_cents) * to_ten_thousandths(tcs_pct), 1_000_000)
    } else {
        0
    };
    let total_cents = taxable_cents + tax_cents + tcs_cents - tds_cents;
    let is_credit_note = doc_type.eq_ignore_ascii_case("credit_note") || total_cents < 0;

    let due = explicit_due.unwrap_or(if is_credit_note { "" } else { "2027-01-19" });
    let terms = explicit_terms.unwrap_or(if is_credit_note { "Credit Applied" } else { "Net 30" });

    let mut from_full = from.to_string();
    if !gstin.is_empty() {
        let id_lbl = if curr_code == "INR" { "GSTIN" } else { "VAT/Tax ID" };
        from_full.push_str(&format!("; {id_lbl}: {gstin}"));
    }
    let mut to_full = to.to_string();
    if !buyer_gstin.is_empty() {
        let id_lbl = if curr_code == "INR" { "GSTIN" } else { "VAT/Tax ID" };
        to_full.push_str(&format!("; {id_lbl}: {buyer_gstin}"));
    }
    if !place_of_supply.is_empty() {
        if !state_code.is_empty() {
            to_full.push_str(&format!("; Place of Supply: {place_of_supply} (Code {state_code})"));
        } else {
            to_full.push_str(&format!("; Place of Supply: {place_of_supply}"));
        }
    }

    let doc_title = if is_credit_note {
        if curr_code == "INR" && (!gstin.is_empty() || tax_pct > 0.0) {
            "GST CREDIT NOTE"
        } else {
            "CREDIT NOTE"
        }
    } else if !irn.is_empty() {
        "E-INVOICE (TAX INVOICE)"
    } else if !gstin.is_empty() || (curr_code == "INR" && tax_pct > 0.0) {
        "TAX INVOICE"
    } else {
        "INVOICE"
    };
    let footer = v
        .get("footer")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            let kind_lbl = if is_credit_note { "Credit Note" } else { "Invoice" };
            format!("{kind_lbl} {number} · Generated by RattleDoc · Page {{page}} of {{pages}}")
        });

    let mut rdoc = String::with_capacity(2048);
    rdoc.push_str(&format!(
        "---\nmode: invoice\npage: {page}\ntheme: {theme}\ntitle: {doc_title}\nfooter: {footer}\n"
    ));
    if !watermark.is_empty() {
        rdoc.push_str(&format!("watermark: {}\n", clean_cell(watermark)));
    }
    rdoc.push_str("---\n\n");

    rdoc.push_str(":::invoice\n");
    rdoc.push_str(&format!("number: {number}\n"));
    rdoc.push_str(&format!("issued: {issued}\n"));
    if !due.is_empty() {
        rdoc.push_str(&format!("due: {due}\n"));
    }
    rdoc.push_str(&format!("currency: {curr_code}\n"));
    if !terms.is_empty() {
        rdoc.push_str(&format!("terms: {terms}\n"));
    }
    rdoc.push_str(&format!("from: {}\n", clean_cell(&from_full)));
    rdoc.push_str(&format!("to: {}\n", clean_cell(&to_full)));
    rdoc.push_str(":::\n\n");

    // India GST IRP / NIC e-Invoice compliance header strip (+ NIC signed QR when provided)
    if !irn.is_empty() || !ack_no.is_empty() || !eway_bill_no.is_empty() || reverse_charge || !supply_type.is_empty() {
        let mut irp_lines = Vec::new();
        if !irn.is_empty() {
            irp_lines.push(format!("**IRN:** `{}`", clean_cell(irn)));
        }
        let mut meta_bits = Vec::new();
        if !ack_no.is_empty() { meta_bits.push(format!("**Ack No:** {}", clean_cell(ack_no))); }
        if !ack_date.is_empty() { meta_bits.push(format!("**Ack Date:** {}", clean_cell(ack_date))); }
        if !supply_type.is_empty() { meta_bits.push(format!("**Supply:** {}", clean_cell(supply_type))); }
        meta_bits.push(format!("**Reverse Charge:** {}", if reverse_charge { "Yes" } else { "No" }));
        if !eway_bill_no.is_empty() { meta_bits.push(format!("**E-Way Bill:** {}", clean_cell(eway_bill_no))); }
        if !vehicle_no.is_empty() { meta_bits.push(format!("**Vehicle:** {}", clean_cell(vehicle_no))); }
        irp_lines.push(meta_bits.join(" · "));

        if !signed_qr.is_empty() {
            rdoc.push_str(":::columns 2\n");
            rdoc.push_str(":::callout info\ntitle: GST e-Invoice (IRP / NIC Verified)\n");
            rdoc.push_str(&irp_lines.join("  "));
            rdoc.push_str("\n:::\n:::col\n:::qr\n");
            rdoc.push_str(&format!("data: {}\n", clean_cell(signed_qr)));
            rdoc.push_str("size: 96\nalign: right\ncaption: Signed e-Invoice QR (IRP)\n:::\n:::\n\n");
        } else {
            rdoc.push_str(":::callout info\ntitle: GST e-Invoice Compliance Details\n");
            rdoc.push_str(&irp_lines.join("  "));
            rdoc.push_str("\n:::\n\n");
        }
    }

    let code_col_hdr = if curr_code == "INR" { "HSN/SAC" } else { "Code" };
    if has_hsn {
        rdoc.push_str(&format!(":::table\nalign: l,c,r,r,r\nDescription | {code_col_hdr} | Qty | Unit Price | Amount\n"));
    } else {
        rdoc.push_str(":::table\nalign: l,r,r,r\nDescription | Qty | Unit Price | Amount\n");
    }
    for row in &table_rows {
        rdoc.push_str(row);
        rdoc.push('\n');
    }
    rdoc.push_str(":::\n\n");

    rdoc.push_str(":::totals\n");
    rdoc.push_str(&format!(
        "Subtotal | {}\n",
        format_money_cents(prefix, curr_code, subtotal_cents)
    ));
    if discount_pct > 0.0 {
        rdoc.push_str(&format!(
            "Discount ({}%) | {}\n",
            format_rate_pct(discount_pct),
            format_money_cents(prefix, curr_code, -discount_cents)
        ));
    }
    if split_intra_gst {
        let half_rate = format_rate_pct(tax_pct * 0.5);
        rdoc.push_str(&format!(
            "CGST ({half_rate}%) | {}\n",
            format_money_cents(prefix, curr_code, cgst_cents)
        ));
        rdoc.push_str(&format!(
            "SGST ({half_rate}%) | {}\n",
            format_money_cents(prefix, curr_code, sgst_cents)
        ));
    } else if tax_pct > 0.0 {
        let eff_label = if gst_mode.eq_ignore_ascii_case("inter") {
            "IGST"
        } else {
            tax_label
        };
        rdoc.push_str(&format!(
            "{eff_label} ({}%) | {}\n",
            format_rate_pct(tax_pct),
            format_money_cents(prefix, curr_code, tax_cents)
        ));
    }
    if tds_cents > 0 {
        rdoc.push_str(&format!(
            "Less: TDS ({}%) | {}\n",
            format_rate_pct(tds_pct),
            format_money_cents(prefix, curr_code, -tds_cents)
        ));
    }
    if tcs_cents > 0 {
        rdoc.push_str(&format!(
            "Add: TCS ({}%) | {}\n",
            format_rate_pct(tcs_pct),
            format_money_cents(prefix, curr_code, tcs_cents)
        ));
    }
    let grand_label = if is_credit_note {
        format!("Total Credit ({curr_code})")
    } else if tds_cents > 0 || tcs_cents > 0 {
        format!("Net Payable ({curr_code})")
    } else {
        format!("Total Due ({curr_code})")
    };
    rdoc.push_str(&format!(
        "{grand_label} | {}\n",
        format_money_cents(prefix, curr_code, total_cents)
    ));
    rdoc.push_str(":::\n");

    if curr_code == "INR" {
        rdoc.push_str(&format!(
            "\n**Amount in Words:** {}\n",
            amount_in_words_inr_cents(total_cents)
        ));
    }

    // Tax summary breakdown table grouped by item code / HSN / SAC
    if has_hsn && tax_pct > 0.0 && show_hsn_summary && !hsn_buckets.is_empty() {
        let summary_title = if curr_code == "INR" {
            "HSN/SAC Tax Summary"
        } else {
            "Tax Summary"
        };
        rdoc.push_str(&format!("\n### {summary_title}\n\n"));
        if split_intra_gst {
            let half_rate = format_rate_pct(tax_pct * 0.5);
            let half_bps = to_ten_thousandths(tax_pct * 0.5);
            rdoc.push_str(&format!(
                ":::table\nalign: c,r,r,r,r,r\n{code_col_hdr} | Taxable Value | CGST % | CGST Amt | SGST Amt | Total Tax\n"
            ));
            for (hsn_code, raw_val) in &hsn_buckets {
                let h_disc = div_round_half_up(*raw_val * disc_bps, 1_000_000);
                let h_taxable = *raw_val - h_disc;
                let h_half = div_round_half_up(h_taxable * half_bps, 1_000_000);
                rdoc.push_str(&format!(
                    "{} | {} | {}% | {} | {} | {}\n",
                    clean_cell(hsn_code),
                    format_money_cents(prefix, curr_code, h_taxable),
                    half_rate,
                    format_money_cents(prefix, curr_code, h_half),
                    format_money_cents(prefix, curr_code, h_half),
                    format_money_cents(prefix, curr_code, h_half + h_half),
                ));
            }
            rdoc.push_str(":::\n");
        } else {
            let rate_s = format_rate_pct(tax_pct);
            let tax_bps = to_ten_thousandths(tax_pct);
            let eff_tax_lbl = if gst_mode.eq_ignore_ascii_case("inter") {
                "IGST"
            } else {
                tax_label
            };
            rdoc.push_str(&format!(
                ":::table\nalign: c,r,r,r\n{code_col_hdr} | Taxable Value | {eff_tax_lbl} % | {eff_tax_lbl} Amount\n"
            ));
            for (hsn_code, raw_val) in &hsn_buckets {
                let h_disc = div_round_half_up(*raw_val * disc_bps, 1_000_000);
                let h_taxable = *raw_val - h_disc;
                let h_tax = div_round_half_up(h_taxable * tax_bps, 1_000_000);
                rdoc.push_str(&format!(
                    "{} | {} | {}% | {}\n",
                    clean_cell(hsn_code),
                    format_money_cents(prefix, curr_code, h_taxable),
                    rate_s,
                    format_money_cents(prefix, curr_code, h_tax),
                ));
            }
            rdoc.push_str(":::\n");
        }
    }

    let mut callout_parts = Vec::new();
    let show_upi_qr = !upi_id.is_empty() && total_cents > 0;
    if show_upi_qr {
        callout_parts.push(format!(
            "Scan QR or pay via UPI ID: {upi_id} (Ref: {number} · Amount: {})",
            format_money_cents(prefix, curr_code, total_cents)
        ));
    }
    if !bank_details.is_empty() {
        callout_parts.push(bank_details.to_string());
    }
    if !notes.is_empty() {
        callout_parts.push(notes.to_string());
    }

    if show_upi_qr {
        let payee_name = from.split(';').next().unwrap_or("Merchant").trim();
        let upi_uri = format!(
            "upi://pay?pa={}&pn={}&am={:.2}&cu={}&tn={}",
            url_encode_upi(upi_id),
            url_encode_upi(payee_name),
            cents_to_f64(total_cents),
            curr_code,
            url_encode_upi(number)
        );
        rdoc.push_str("\n:::columns 2\n");
        rdoc.push_str(":::callout info\ntitle: Payment Instructions\n");
        rdoc.push_str(&callout_parts.join(" · "));
        rdoc.push_str("\n:::\n");
        rdoc.push_str(":::col\n");
        rdoc.push_str(":::qr\n");
        rdoc.push_str(&format!("data: {upi_uri}\n"));
        rdoc.push_str("size: 102\n");
        rdoc.push_str("align: right\n");
        rdoc.push_str(&format!(
            "caption: Scan to pay {} via UPI\n",
            format_money_cents(prefix, curr_code, total_cents)
        ));
        rdoc.push_str(":::\n");
        rdoc.push_str(":::\n");
    } else if !callout_parts.is_empty() {
        let box_title = if is_credit_note {
            "Credit Note Details"
        } else {
            "Payment Instructions"
        };
        rdoc.push_str(&format!("\n:::callout info\ntitle: {box_title}\n"));
        rdoc.push_str(&callout_parts.join(" · "));
        rdoc.push_str("\n:::\n");
    }

    if !signatory.is_empty() {
        let seller_name = from.split(';').next().unwrap_or("Authorized Signatory").trim();
        rdoc.push_str("\n:::signature\n");
        rdoc.push_str(&format!(
            "{} | Authorized Signatory ({}) | Date: {}\n",
            clean_cell(signatory),
            clean_cell(seller_name),
            issued
        ));
        rdoc.push_str(":::\n");
    }

    let facturx_xml = if want_facturx {
        let mut s_parts = from.split(';').map(str::trim);
        let s_name = s_parts.next().unwrap_or("Seller").to_string();
        let s_addr = s_parts.collect::<Vec<_>>().join(", ");
        let mut b_parts = to.split(';').map(str::trim);
        let b_name = b_parts.next().unwrap_or("Buyer").to_string();
        let b_addr = b_parts.collect::<Vec<_>>().join(", ");
        Some(generate_facturx_xml(&FacturxInvoiceData {
            number: number.to_string(),
            issue_date_iso: issued.to_string(),
            due_date_iso: due.to_string(),
            is_credit_note,
            currency_code: curr_code.to_string(),
            seller_name: s_name,
            seller_address: if s_addr.is_empty() { "Address".to_string() } else { s_addr },
            seller_tax_id: gstin.to_string(),
            seller_country: seller_country.to_string(),
            buyer_name: b_name,
            buyer_address: if b_addr.is_empty() { "Address".to_string() } else { b_addr },
            buyer_tax_id: buyer_gstin.to_string(),
            buyer_country: buyer_country.to_string(),
            tax_rate_pct: format_rate_pct(tax_pct),
            subtotal_str: format!("{:.2}", cents_to_f64(subtotal_cents)),
            discount_str: format!("{:.2}", cents_to_f64(discount_cents)),
            taxable_str: format!("{:.2}", cents_to_f64(taxable_cents)),
            tax_total_str: format!("{:.2}", cents_to_f64(tax_cents)),
            grand_total_str: format!("{:.2}", cents_to_f64(total_cents)),
            lines: fx_lines,
        }))
    } else {
        None
    };

    Ok(ComputedInvoice {
        rdoc,
        subtotal: cents_to_f64(subtotal_cents),
        discount_amount: cents_to_f64(discount_cents),
        tax_amount: cents_to_f64(tax_cents),
        total: cents_to_f64(total_cents),
        currency_code: curr_code.to_string(),
        line_count: table_rows.len(),
        is_credit_note,
        facturx_xml,
    })
}

fn it_get_sac(item: &JsonValue) -> Option<&JsonValue> {
    item.get("sac")
}

/// Build a deterministic Account / Billing Statement PDF from structured JSON using exact `i128` cents.
pub fn build_statement_from_json(v: &JsonValue) -> Result<ComputedStatement, &'static str> {
    let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("Account Statement");
    let issuer = v.get("issuer").and_then(|x| x.as_str()).unwrap_or("Mercury Treasury Services");
    let account_name = v.get("account_name").and_then(|x| x.as_str()).unwrap_or("Primary Operating Account");
    let account_number = v.get("account_number").and_then(|x| x.as_str()).unwrap_or("ACCT-8842-0019");
    let period = v.get("period").and_then(|x| x.as_str()).unwrap_or("2026-12-01 – 2026-12-31");
    let theme = v.get("theme").and_then(|x| x.as_str()).unwrap_or("slate");
    let page = v.get("page").and_then(|x| x.as_str()).unwrap_or("a4");
    let watermark = v.get("watermark").and_then(|x| x.as_str()).unwrap_or("");
    let curr_in = v.get("currency").and_then(|x| x.as_str()).unwrap_or("USD");
    let (prefix, curr_code) = currency_prefix(curr_in);
    let opening_cents = to_cents(v.get("opening_balance").and_then(|x| x.as_f64()).unwrap_or(0.0));

    let tx_arr = v
        .get("transactions")
        .and_then(|x| x.as_array())
        .ok_or("statement JSON requires 'transactions' array")?;

    let mut running_cents = opening_cents;
    let mut total_debits_cents: i128 = 0;
    let mut total_credits_cents: i128 = 0;
    let mut rows = Vec::with_capacity(tx_arr.len());

    for tx in tx_arr {
        let date = tx.get("date").and_then(|x| x.as_str()).unwrap_or("—");
        let desc = tx.get("description").and_then(|x| x.as_str()).unwrap_or("Transaction");
        let reference = tx.get("reference").and_then(|x| x.as_str()).unwrap_or("—");
        let debit_cents = to_cents(tx.get("debit").and_then(|x| x.as_f64()).unwrap_or(0.0)).max(0);
        let credit_cents = to_cents(tx.get("credit").and_then(|x| x.as_f64()).unwrap_or(0.0)).max(0);
        total_debits_cents += debit_cents;
        total_credits_cents += credit_cents;
        running_cents = running_cents + credit_cents - debit_cents;
        let debit_s = if debit_cents > 0 {
            format_money_cents(prefix, curr_code, debit_cents)
        } else {
            "—".to_string()
        };
        let credit_s = if credit_cents > 0 {
            format_money_cents(prefix, curr_code, credit_cents)
        } else {
            "—".to_string()
        };
        rows.push(format!(
            "{} | {} ({}) | {} | {} | {}",
            clean_cell(date),
            clean_cell(desc),
            clean_cell(reference),
            debit_s,
            credit_s,
            format_money_cents(prefix, curr_code, running_cents)
        ));
    }

    let closing_cents = running_cents;
    let net_change_cents = closing_cents - opening_cents;
    let net_tone = if net_change_cents >= 0 { "up" } else { "down" };

    let mut rdoc = String::with_capacity(2048);
    rdoc.push_str(&format!(
        "---\nmode: report\npage: {page}\ntheme: {theme}\ntitle: {}\nheader: {} · {}\nfooter: {} · Account {} · Page {{page}} of {{pages}}\n",
        clean_cell(title),
        clean_cell(issuer),
        clean_cell(period),
        clean_cell(issuer),
        clean_cell(account_number)
    ));
    if !watermark.is_empty() {
        rdoc.push_str(&format!("watermark: {}\n", clean_cell(watermark)));
    }
    rdoc.push_str("---\n\n");

    rdoc.push_str(&format!("# {}\n\n", clean_cell(title)));
    rdoc.push_str(&format!(
        "**Account Holder:** {} · **Account #:** `{}` · **Statement Period:** {} · **Currency:** {}\n\n",
        clean_cell(account_name),
        clean_cell(account_number),
        clean_cell(period),
        curr_code
    ));

    rdoc.push_str(":::kpi\n");
    rdoc.push_str(&format!(
        "Opening Balance | {} | Start of Period | neutral\n",
        format_money_cents(prefix, curr_code, opening_cents)
    ));
    rdoc.push_str(&format!(
        "Total Credits | {} | Inflows | up\n",
        format_money_cents(prefix, curr_code, total_credits_cents)
    ));
    rdoc.push_str(&format!(
        "Total Debits | {} | Outflows | down\n",
        format_money_cents(prefix, curr_code, total_debits_cents)
    ));
    rdoc.push_str(&format!(
        "Closing Balance | {} | Net {} | {}\n",
        format_money_cents(prefix, curr_code, closing_cents),
        format_money_cents(prefix, curr_code, net_change_cents),
        net_tone
    ));
    rdoc.push_str(":::\n\n");

    rdoc.push_str("## Transaction Ledger\n\n");
    rdoc.push_str(":::table\nalign: l,l,r,r,r\nDate | Description & Ref | Debit | Credit | Balance\n");
    for r in &rows {
        rdoc.push_str(r);
        rdoc.push('\n');
    }
    rdoc.push_str(":::\n\n");

    rdoc.push_str(":::callout info\ntitle: Reconciliation Notice\n");
    rdoc.push_str(&format!(
        "Deterministic exact-integer ledger computed across {} posted entries ({}). Closing balance verified as {} ({}).",
        rows.len(),
        clean_cell(period),
        format_money_cents(prefix, curr_code, closing_cents),
        curr_code
    ));
    rdoc.push_str("\n:::\n");

    Ok(ComputedStatement {
        rdoc,
        opening_balance: cents_to_f64(opening_cents),
        total_debits: cents_to_f64(total_debits_cents),
        total_credits: cents_to_f64(total_credits_cents),
        closing_balance: cents_to_f64(closing_cents),
        currency_code: curr_code.to_string(),
        tx_count: rows.len(),
    })
}

/// Build a full executive / operational report `.rdoc` directly from structured JSON so AI agents
/// never have to write custom `.rdoc` syntax unless they want to.
pub fn build_report_from_json(v: &JsonValue) -> Result<ComputedReport, &'static str> {
    let title = v
        .get("title")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or("report JSON requires non-empty 'title'")?;
    let subtitle = v.get("subtitle").and_then(|x| x.as_str()).unwrap_or("");
    let badge = v.get("badge").and_then(|x| x.as_str()).unwrap_or("");
    let author = v.get("author").and_then(|x| x.as_str()).unwrap_or("");
    let date = v.get("date").and_then(|x| x.as_str()).unwrap_or("");
    let theme = v.get("theme").and_then(|x| x.as_str()).unwrap_or("slate");
    let page = v.get("page").and_then(|x| x.as_str()).unwrap_or("a4");
    let watermark = v.get("watermark").and_then(|x| x.as_str()).unwrap_or("");
    let header = v.get("header").and_then(|x| x.as_str()).unwrap_or(title);
    let footer = v
        .get("footer")
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| format!("{} · Page {{page}} of {{pages}}", clean_cell(title)));

    let mut rdoc = String::with_capacity(4096);
    rdoc.push_str(&format!(
        "---\nmode: report\npage: {page}\ntheme: {theme}\ntitle: {}\nheader: {}\nfooter: {}\n",
        clean_cell(title),
        clean_cell(header),
        clean_cell(&footer)
    ));
    if !watermark.is_empty() {
        rdoc.push_str(&format!("watermark: {}\n", clean_cell(watermark)));
    }
    rdoc.push_str("---\n\n");

    // Cover banner if badge or subtitle provided, else H1
    if !badge.is_empty() || !subtitle.is_empty() {
        rdoc.push_str(":::cover\n");
        if !badge.is_empty() {
            rdoc.push_str(&format!("badge: {}\n", clean_cell(badge)));
        }
        rdoc.push_str(&format!("title: {}\n", clean_cell(title)));
        if !subtitle.is_empty() {
            rdoc.push_str(&format!("subtitle: {}\n", clean_cell(subtitle)));
        }
        let mut meta_parts = Vec::new();
        if !author.is_empty() { meta_parts.push(clean_cell(author)); }
        if !date.is_empty() { meta_parts.push(clean_cell(date)); }
        if !meta_parts.is_empty() {
            rdoc.push_str(&format!("meta: {}\n", meta_parts.join(" · ")));
        }
        rdoc.push_str(":::\n\n");
    } else {
        rdoc.push_str(&format!("# {}\n\n", clean_cell(title)));
    }

    // Optional top-level KPI row
    if let Some(kpis) = v.get("kpis").and_then(|x| x.as_array()) {
        if !kpis.is_empty() {
            rdoc.push_str(":::kpi\n");
            for k in kpis.iter().take(4) {
                let lbl = k.get("label").and_then(|x| x.as_str()).unwrap_or("Metric");
                let val = k.get("value").and_then(|x| x.as_str()).unwrap_or("0");
                let delta = k.get("delta").and_then(|x| x.as_str()).unwrap_or("");
                let tone = k.get("tone").and_then(|x| x.as_str()).unwrap_or("neutral");
                rdoc.push_str(&format!(
                    "{} | {} | {} | {}\n",
                    clean_cell(lbl),
                    clean_cell(val),
                    clean_cell(delta),
                    clean_cell(tone)
                ));
            }
            rdoc.push_str(":::\n\n");
        }
    }

    let mut section_count = 0usize;
    if let Some(sections) = v.get("sections").and_then(|x| x.as_array()) {
        for sec in sections {
            section_count += 1;
            if let Some(h) = sec.get("heading").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
                rdoc.push_str(&format!("## {}\n\n", clean_cell(h)));
            }
            if let Some(body) = sec.get("body").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
                rdoc.push_str(body.trim());
                rdoc.push_str("\n\n");
            }
            if let Some(bullets) = sec.get("bullets").and_then(|x| x.as_array()) {
                for b in bullets {
                    if let Some(s) = b.as_str() {
                        rdoc.push_str(&format!("- {}\n", s.trim()));
                    }
                }
                rdoc.push('\n');
            }
            if let Some(tasks) = sec.get("tasks").and_then(|x| x.as_array()) {
                for t in tasks {
                    let done = t.get("done").and_then(|x| x.as_bool()).unwrap_or(false);
                    let txt = t.get("text").and_then(|x| x.as_str()).unwrap_or("");
                    if !txt.is_empty() {
                        rdoc.push_str(&format!("- [{}] {}\n", if done { "x" } else { " " }, txt.trim()));
                    }
                }
                rdoc.push('\n');
            }
            if let Some(tbl) = sec.get("table") {
                if let Some(headers) = tbl.get("headers").and_then(|x| x.as_array()) {
                    if !headers.is_empty() {
                        rdoc.push_str(":::table\n");
                        if let Some(align) = tbl.get("align").and_then(|x| x.as_str()) {
                            rdoc.push_str(&format!("align: {}\n", clean_cell(align)));
                        }
                        let hdr_s: Vec<String> = headers
                            .iter()
                            .map(|h| clean_cell(h.as_str().unwrap_or("")))
                            .collect();
                        rdoc.push_str(&hdr_s.join(" | "));
                        rdoc.push('\n');
                        if let Some(rows) = tbl.get("rows").and_then(|x| x.as_array()) {
                            for row in rows {
                                if let Some(cells) = row.as_array() {
                                    let cs: Vec<String> = cells
                                        .iter()
                                        .map(|c| {
                                            if let Some(s) = c.as_str() {
                                                clean_cell(s)
                                            } else if let Some(n) = c.as_f64() {
                                                format_qty(n)
                                            } else {
                                                String::new()
                                            }
                                        })
                                        .collect();
                                    rdoc.push_str(&cs.join(" | "));
                                    rdoc.push('\n');
                                }
                            }
                        }
                        rdoc.push_str(":::\n\n");
                    }
                }
            }
            if let Some(ch) = sec.get("chart") {
                let kind = ch.get("kind").and_then(|x| x.as_str()).unwrap_or("bar");
                rdoc.push_str(&format!(":::chart {}\n", clean_cell(kind)));
                if let Some(ct) = ch.get("title").and_then(|x| x.as_str()) {
                    rdoc.push_str(&format!("title: {}\n", clean_cell(ct)));
                }
                if let Some(u) = ch.get("unit").and_then(|x| x.as_str()) {
                    rdoc.push_str(&format!("unit: {}\n", clean_cell(u)));
                }
                if let Some(items) = ch.get("items").and_then(|x| x.as_array()) {
                    for it in items {
                        let lbl = it.get("label").and_then(|x| x.as_str()).unwrap_or("");
                        let val = it.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0).max(0.0).round() as u64;
                        if let Some(col) = it.get("color").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                            rdoc.push_str(&format!("{} | {} | {}\n", clean_cell(lbl), val, clean_cell(col)));
                        } else {
                            rdoc.push_str(&format!("{} | {}\n", clean_cell(lbl), val));
                        }
                    }
                }
                rdoc.push_str(":::\n\n");
            }
            if let Some(pr) = sec.get("progress") {
                rdoc.push_str(":::progress\n");
                if let Some(pt) = pr.get("title").and_then(|x| x.as_str()) {
                    rdoc.push_str(&format!("title: {}\n", clean_cell(pt)));
                }
                if let Some(items) = pr.get("items").and_then(|x| x.as_array()) {
                    for it in items {
                        let lbl = it.get("label").and_then(|x| x.as_str()).unwrap_or("");
                        let val = it.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0).max(0.0).round() as u64;
                        let max = it.get("max").and_then(|x| x.as_f64()).unwrap_or(100.0).max(1.0).round() as u64;
                        let right = it.get("right").and_then(|x| x.as_str()).unwrap_or("");
                        if !right.is_empty() {
                            rdoc.push_str(&format!("{} | {} | {} | {}\n", clean_cell(lbl), val, max, clean_cell(right)));
                        } else {
                            rdoc.push_str(&format!("{} | {} | {}\n", clean_cell(lbl), val, max));
                        }
                    }
                }
                rdoc.push_str(":::\n\n");
            }
            if let Some(tl) = sec.get("timeline") {
                rdoc.push_str(":::timeline\n");
                if let Some(tt) = tl.get("title").and_then(|x| x.as_str()) {
                    rdoc.push_str(&format!("title: {}\n", clean_cell(tt)));
                }
                if let Some(items) = tl.get("items").and_then(|x| x.as_array()) {
                    for it in items {
                        let d = it.get("date").and_then(|x| x.as_str()).unwrap_or("");
                        let t = it.get("title").and_then(|x| x.as_str()).unwrap_or("");
                        let det = it.get("detail").and_then(|x| x.as_str()).unwrap_or("");
                        rdoc.push_str(&format!("{} | {} | {}\n", clean_cell(d), clean_cell(t), clean_cell(det)));
                    }
                }
                rdoc.push_str(":::\n\n");
            }
            if let Some(co) = sec.get("callout") {
                let kind = co.get("kind").and_then(|x| x.as_str()).unwrap_or("info");
                let ct = co.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let cb = co.get("body").and_then(|x| x.as_str()).unwrap_or("");
                rdoc.push_str(&format!(":::callout {}\n", clean_cell(kind)));
                if !ct.is_empty() {
                    rdoc.push_str(&format!("title: {}\n", clean_cell(ct)));
                }
                rdoc.push_str(cb.trim());
                rdoc.push_str("\n:::\n\n");
            }
            if let Some(img) = sec.get("image") {
                if let Some(src) = img.get("src").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    rdoc.push_str(":::image\n");
                    rdoc.push_str(&format!("src: {src}\n"));
                    if let Some(w) = img.get("width").and_then(|x| x.as_f64()) {
                        rdoc.push_str(&format!("width: {}\n", w.round() as u32));
                    }
                    if let Some(h) = img.get("height").and_then(|x| x.as_f64()) {
                        rdoc.push_str(&format!("height: {}\n", h.round() as u32));
                    }
                    if let Some(al) = img.get("align").and_then(|x| x.as_str()) {
                        rdoc.push_str(&format!("align: {}\n", clean_cell(al)));
                    }
                    if let Some(cap) = img.get("caption").and_then(|x| x.as_str()) {
                        rdoc.push_str(&format!("caption: {}\n", clean_cell(cap)));
                    }
                    rdoc.push_str(":::\n\n");
                }
            }
            if let Some(qr) = sec.get("qr") {
                if let Some(data) = qr.get("data").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    rdoc.push_str(":::qr\n");
                    rdoc.push_str(&format!("data: {data}\n"));
                    if let Some(sz) = qr.get("size").and_then(|x| x.as_f64()) {
                        rdoc.push_str(&format!("size: {}\n", sz.round() as u32));
                    }
                    if let Some(al) = qr.get("align").and_then(|x| x.as_str()) {
                        rdoc.push_str(&format!("align: {}\n", clean_cell(al)));
                    }
                    if let Some(cap) = qr.get("caption").and_then(|x| x.as_str()) {
                        rdoc.push_str(&format!("caption: {}\n", clean_cell(cap)));
                    }
                    rdoc.push_str(":::\n\n");
                }
            }
        }
    }

    if let Some(sigs) = v.get("signatories").and_then(|x| x.as_array()) {
        if !sigs.is_empty() {
            rdoc.push_str(":::signature\n");
            for s in sigs.iter().take(2) {
                let n = s.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let r = s.get("role").and_then(|x| x.as_str()).unwrap_or("");
                let d = s.get("date").and_then(|x| x.as_str()).unwrap_or(date);
                rdoc.push_str(&format!("{} | {} | {}\n", clean_cell(n), clean_cell(r), clean_cell(d)));
            }
            rdoc.push_str(":::\n");
        }
    }

    Ok(ComputedReport {
        rdoc,
        title: title.to_string(),
        section_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse_json;

    #[test]
    fn indian_gst_invoice_math_and_lakh_format() {
        let j = parse_json(
            r#"{
              "invoice_number":"INV-108","currency":"INR","gstin":"29AABCA1234F1Z5",
              "buyer_gstin":"29BBBCK9876E1Z2","gst_mode":"intra","upi_id":"arnav@icici",
              "discount_pct":5,"tax_pct":18,
              "items":[
                {"description":"License","hsn":"998314","qty":1,"unit_price":95000},
                {"description":"MCP","hsn":"998313","qty":2,"unit_price":20000}
              ]
            }"#,
        )
        .unwrap();
        let inv = build_invoice_from_json(&j).unwrap();
        assert!(!inv.is_credit_note);
        assert!((inv.subtotal - 135000.0).abs() < 0.001);
        assert!((inv.discount_amount - 6750.0).abs() < 0.001);
        assert!((inv.tax_amount - 23085.0).abs() < 0.001);
        assert!((inv.total - 151335.0).abs() < 0.001);
        assert!(inv.rdoc.contains("₹1,51,335.00"));
        assert!(inv.rdoc.contains("CGST (9%)"));
        assert!(inv.rdoc.contains("SGST (9%)"));
        assert!(inv.rdoc.contains(":::qr"));
        assert!(inv.rdoc.contains("Indian Rupees One Lakh Fifty One Thousand Three Hundred Thirty Five Only"));
        assert!(inv.rdoc.contains("Acme%20Corp"));
        assert!(!inv.rdoc.contains("pn=Acme+"));
    }

    #[test]
    fn cgst_equals_sgst_on_half_paisa_boundary() {
        // Taxable = 1834711.25 -> combined 18% = 330248.025 (would split .02/.01 if naive);
        // Independent statutory 9% heads: 1834711.25 * 0.09 = 165124.0125 -> 165124.01 EACH!
        let j = parse_json(
            r#"{
              "invoice_number":"INV-HALF","currency":"INR","gstin":"29AABCA1234F1Z5",
              "buyer_gstin":"29BBBCK9876E1Z2","gst_mode":"intra","tax_pct":18,
              "items":[{"description":"Enterprise Volume","qty":1,"unit_price":1834711.25}]
            }"#,
        )
        .unwrap();
        let inv = build_invoice_from_json(&j).unwrap();
        assert!(inv.rdoc.contains("CGST (9%) | ₹1,65,124.01"));
        assert!(inv.rdoc.contains("SGST (9%) | ₹1,65,124.01"));
        assert!(inv.rdoc.contains("Total Due (INR) | ₹21,64,959.27"));
        assert!((inv.total - 2164959.27).abs() < 0.001);
    }

    #[test]
    fn negative_credit_note_preserves_signed_totals_and_skips_upi_qr() {
        let j = parse_json(
            r#"{
              "invoice_number":"CN-2026-042","currency":"USD","tax_pct":8.875,"upi_id":"pay@co",
              "items":[
                {"description":"Fractional Unit","qty":3,"unit_price":0.3333},
                {"description":"SLA Credit Refund","qty":1,"unit_price":-50.00}
              ]
            }"#,
        )
        .unwrap();
        let inv = build_invoice_from_json(&j).unwrap();
        assert!(inv.is_credit_note);
        assert!(inv.rdoc.contains("CREDIT NOTE"));
        assert!(inv.rdoc.contains("Tax (8.875%)"));
        assert!(inv.rdoc.contains("$0.3333"));
        assert!(!inv.rdoc.contains("due:"));
        assert!(!inv.rdoc.contains("Net 30"));
        assert!(!inv.rdoc.contains(":::qr"));
    }

    #[test]
    fn exact_i128_prevents_floating_point_penny_drift() {
        // 0.1 + 0.2 repeated 100 times in naive f64 drifts; i128 stays exact 30.00
        let mut items = Vec::new();
        for _ in 0..100 {
            items.push(r#"{"description":"Micro-fee","qty":1,"unit_price":0.10}"#);
            items.push(r#"{"description":"Micro-fee 2","qty":1,"unit_price":0.20}"#);
        }
        let payload = format!(r#"{{"currency":"USD","items":[{}]}}"#, items.join(","));
        let j = parse_json(&payload).unwrap();
        let inv = build_invoice_from_json(&j).unwrap();
        assert_eq!(inv.total, 30.0);
        assert!(inv.rdoc.contains("$30.00"));
    }

    #[test]
    fn statement_running_balance_is_exact() {
        let j = parse_json(
            r#"{
              "currency":"INR","opening_balance":250000,
              "transactions":[
                {"date":"2026-12-03","description":"Inflow","credit":180000},
                {"date":"2026-12-10","description":"Outflow","debit":42500}
              ]
            }"#,
        )
        .unwrap();
        let st = build_statement_from_json(&j).unwrap();
        assert!((st.closing_balance - 387500.0).abs() < 0.001);
        assert!(st.rdoc.contains("₹3,87,500.00"));
    }

    #[test]
    fn report_json_compiles_charts_tables_and_tasks() {
        let j = parse_json(
            r#"{
              "title":"Q4 Engineering Review","badge":"BOARD PACK","subtitle":"Reliability & Latency",
              "kpis":[{"label":"p99 Latency","value":"4.1 ms","delta":"-89%","tone":"up"}],
              "sections":[{
                "heading":"Throughput Trend",
                "chart":{"kind":"line","title":"PDFs/sec","items":[{"label":"Q1","value":400},{"label":"Q4","value":1800}]},
                "tasks":[{"done":true,"text":"TTF subsetting"},{"done":false,"text":"WASM build"}]
              }]
            }"#,
        )
        .unwrap();
        let rep = build_report_from_json(&j).unwrap();
        assert_eq!(rep.section_count, 1);
        assert!(rep.rdoc.contains(":::chart line"));
        assert!(rep.rdoc.contains("- [x] TTF subsetting"));
        assert!(rep.rdoc.contains("- [ ] WASM build"));
    }
}
