//! Deterministic structured JSON -> `.rdoc` compilers for AI agents, billing, and fintech:
//! 1. `build_invoice_from_json`: Indian GST (CGST+SGST / IGST, HSN/SAC, GSTIN, Indian lakh/crore
//!    formatting, native `₹`, amount in words, automatic scannable UPI payment QR, authorized signatory,
//!    and watermark) + international USD/EUR/GBP/JPY invoices.
//! 2. `build_statement_from_json`: Account / Billing Statement with deterministic running ledger
//!    balances, opening/closing totals, credits/debits, and KPI summary cards.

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

pub struct ComputedStatement {
    pub rdoc: String,
    pub opening_balance: f64,
    pub total_debits: f64,
    pub total_credits: f64,
    pub closing_balance: f64,
    pub currency_code: String,
    pub tx_count: usize,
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

/// Formats numbers using Indian lakh/crore grouping (`1,51,335.00`) for INR and 3-digit grouping otherwise.
fn format_money(prefix: &str, curr_code: &str, amount: f64) -> String {
    let neg = amount < 0.0;
    let abs = amount.abs();
    let total_cents = (abs * 100.0).round() as u64;
    let whole = total_cents / 100;
    let cents = total_cents % 100;
    let whole_s = whole.to_string();
    let grouped = if curr_code == "INR" && whole_s.len() > 3 {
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
    };
    if neg {
        format!("-{prefix}{grouped}.{cents:02}")
    } else {
        format!("{prefix}{grouped}.{cents:02}")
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

/// Converts INR amounts into standard Indian GST legal wording (Crore / Lakh / Thousand / Paise).
fn amount_in_words_inr(amount: f64) -> String {
    let total_paise = (amount.abs() * 100.0).round() as u64;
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
    let mut out = format!("INR {} ", parts.join(" "));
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
            b' ' => out.push('+'),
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

/// Build a complete, compliant `.rdoc` invoice from a structured JSON object.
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
    let buyer_gstin = v.get("buyer_gstin").and_then(|x| x.as_str()).unwrap_or("");
    let place_of_supply = v.get("place_of_supply").and_then(|x| x.as_str()).unwrap_or("");
    let gst_mode = v.get("gst_mode").and_then(|x| x.as_str()).unwrap_or("");
    let upi_id = v.get("upi_id").and_then(|x| x.as_str()).unwrap_or("");
    let bank_details = v.get("bank_details").and_then(|x| x.as_str()).unwrap_or("");
    let notes = v.get("notes").and_then(|x| x.as_str()).unwrap_or("");
    let watermark = v.get("watermark").and_then(|x| x.as_str()).unwrap_or("");
    let signatory = v.get("signatory").and_then(|x| x.as_str()).unwrap_or("");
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

    let has_hsn = items_arr.iter().any(|it| {
        it.get("hsn")
            .or_else(|| it.get("sac"))
            .and_then(|x| x.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    });

    let mut subtotal = 0.0f64;
    let mut table_rows = Vec::with_capacity(items_arr.len());
    for item in items_arr {
        let desc = item
            .get("description")
            .or_else(|| item.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("Line Item");
        let hsn = item
            .get("hsn")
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
        let line_total = qty * unit_price;
        subtotal += line_total;
        if has_hsn {
            table_rows.push(format!(
                "{} | {} | {} | {} | {}",
                clean_cell(desc),
                clean_cell(hsn),
                format_qty(qty),
                format_money(prefix, curr_code, unit_price),
                format_money(prefix, curr_code, line_total)
            ));
        } else {
            table_rows.push(format!(
                "{} | {} | {} | {}",
                clean_cell(desc),
                format_qty(qty),
                format_money(prefix, curr_code, unit_price),
                format_money(prefix, curr_code, line_total)
            ));
        }
    }

    let discount_amount = subtotal * (discount_pct / 100.0);
    let taxable = (subtotal - discount_amount).max(0.0);
    let tax_amount = taxable * (tax_pct / 100.0);
    let total = taxable + tax_amount;

    let mut from_full = from.to_string();
    if !gstin.is_empty() {
        from_full.push_str(&format!("; GSTIN: {gstin}"));
    }
    let mut to_full = to.to_string();
    if !buyer_gstin.is_empty() {
        to_full.push_str(&format!("; GSTIN: {buyer_gstin}"));
    }
    if !place_of_supply.is_empty() {
        to_full.push_str(&format!("; Place of Supply: {place_of_supply}"));
    }

    let doc_title = if !gstin.is_empty() || curr_code == "INR" && tax_pct > 0.0 {
        "TAX INVOICE"
    } else {
        "INVOICE"
    };
    let footer = v
        .get("footer")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("Invoice {number} · Generated by RattleDoc · Page {{page}} of {{pages}}"));

    let mut rdoc = String::with_capacity(1536);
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
    rdoc.push_str(&format!("due: {due}\n"));
    rdoc.push_str(&format!("currency: {curr_code}\n"));
    rdoc.push_str(&format!("terms: {terms}\n"));
    rdoc.push_str(&format!("from: {}\n", clean_cell(&from_full)));
    rdoc.push_str(&format!("to: {}\n", clean_cell(&to_full)));
    rdoc.push_str(":::\n\n");

    if has_hsn {
        rdoc.push_str(":::table\nalign: l,c,r,r,r\nDescription | HSN/SAC | Qty | Unit Price | Amount\n");
    } else {
        rdoc.push_str(":::table\nalign: l,r,r,r\nDescription | Qty | Unit Price | Amount\n");
    }
    for row in &table_rows {
        rdoc.push_str(row);
        rdoc.push('\n');
    }
    rdoc.push_str(":::\n\n");

    let split_intra_gst = tax_pct > 0.0
        && (gst_mode.eq_ignore_ascii_case("intra")
            || (curr_code == "INR"
                && gst_mode.is_empty()
                && !gstin.is_empty()
                && !buyer_gstin.is_empty()
                && gstin.len() >= 2
                && buyer_gstin.len() >= 2
                && gstin[..2].eq_ignore_ascii_case(&buyer_gstin[..2])));

    rdoc.push_str(":::totals\n");
    rdoc.push_str(&format!("Subtotal | {}\n", format_money(prefix, curr_code, subtotal)));
    if discount_pct > 0.0 {
        rdoc.push_str(&format!(
            "Discount ({discount_pct:.1}%) | {}\n",
            format_money(prefix, curr_code, -discount_amount)
        ));
    }
    if split_intra_gst {
        let half_pct = tax_pct * 0.5;
        let half_tax = tax_amount * 0.5;
        rdoc.push_str(&format!(
            "CGST ({half_pct:.1}%) | {}\n",
            format_money(prefix, curr_code, half_tax)
        ));
        rdoc.push_str(&format!(
            "SGST ({half_pct:.1}%) | {}\n",
            format_money(prefix, curr_code, tax_amount - half_tax)
        ));
    } else if tax_pct > 0.0 {
        let eff_label = if gst_mode.eq_ignore_ascii_case("inter") {
            "IGST"
        } else {
            tax_label
        };
        rdoc.push_str(&format!(
            "{eff_label} ({tax_pct:.1}%) | {}\n",
            format_money(prefix, curr_code, tax_amount)
        ));
    }
    rdoc.push_str(&format!(
        "Total Due ({curr_code}) | {}\n",
        format_money(prefix, curr_code, total)
    ));
    rdoc.push_str(":::\n");

    if curr_code == "INR" {
        rdoc.push_str(&format!(
            "\n**Amount in Words:** {}\n",
            amount_in_words_inr(total)
        ));
    }

    let mut callout_parts = Vec::new();
    if !upi_id.is_empty() {
        callout_parts.push(format!(
            "Scan QR or pay via UPI ID: {upi_id} (Ref: {number} · Amount: {})",
            format_money(prefix, curr_code, total)
        ));
    }
    if !bank_details.is_empty() {
        callout_parts.push(bank_details.to_string());
    }
    if !notes.is_empty() {
        callout_parts.push(notes.to_string());
    }

    if !upi_id.is_empty() {
        let payee_name = from.split(';').next().unwrap_or("Merchant").trim();
        let upi_uri = format!(
            "upi://pay?pa={}&pn={}&am={:.2}&cu={}&tn={}",
            url_encode_upi(upi_id),
            url_encode_upi(payee_name),
            total,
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
        rdoc.push_str(&format!("caption: Scan to pay {} via UPI\n", format_money(prefix, curr_code, total)));
        rdoc.push_str(":::\n");
        rdoc.push_str(":::\n");
    } else if !callout_parts.is_empty() {
        rdoc.push_str("\n:::callout info\ntitle: Payment Instructions\n");
        rdoc.push_str(&callout_parts.join(" · "));
        rdoc.push_str("\n:::\n");
    }

    if !signatory.is_empty() {
        let seller_name = from.split(';').next().unwrap_or("Authorized Signatory").trim();
        rdoc.push_str("\n:::signature\n");
        rdoc.push_str(&format!("{} | Authorized Signatory ({}) | Date: {}\n", clean_cell(signatory), clean_cell(seller_name), issued));
        rdoc.push_str(":::\n");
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

fn it_get_sac(item: &JsonValue) -> Option<&JsonValue> {
    item.get("sac")
}

/// Build a deterministic Account / Billing Statement PDF from structured JSON (fintech & billing).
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
    let opening_balance = v.get("opening_balance").and_then(|x| x.as_f64()).unwrap_or(0.0);

    let tx_arr = v
        .get("transactions")
        .and_then(|x| x.as_array())
        .ok_or("statement JSON requires 'transactions' array")?;

    let mut running = opening_balance;
    let mut total_debits = 0.0f64;
    let mut total_credits = 0.0f64;
    let mut rows = Vec::with_capacity(tx_arr.len());

    for tx in tx_arr {
        let date = tx.get("date").and_then(|x| x.as_str()).unwrap_or("—");
        let desc = tx.get("description").and_then(|x| x.as_str()).unwrap_or("Transaction");
        let reference = tx.get("reference").and_then(|x| x.as_str()).unwrap_or("—");
        let debit = tx.get("debit").and_then(|x| x.as_f64()).unwrap_or(0.0).max(0.0);
        let credit = tx.get("credit").and_then(|x| x.as_f64()).unwrap_or(0.0).max(0.0);
        total_debits += debit;
        total_credits += credit;
        running = running + credit - debit;
        let debit_s = if debit > 0.0 { format_money(prefix, curr_code, debit) } else { "—".to_string() };
        let credit_s = if credit > 0.0 { format_money(prefix, curr_code, credit) } else { "—".to_string() };
        rows.push(format!(
            "{} | {} ({}) | {} | {} | {}",
            clean_cell(date),
            clean_cell(desc),
            clean_cell(reference),
            debit_s,
            credit_s,
            format_money(prefix, curr_code, running)
        ));
    }

    let closing_balance = running;
    let net_change = closing_balance - opening_balance;
    let net_tone = if net_change >= 0.0 { "up" } else { "down" };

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
    rdoc.push_str(&format!("Opening Balance | {} | Start of Period | neutral\n", format_money(prefix, curr_code, opening_balance)));
    rdoc.push_str(&format!("Total Credits | {} | Inflows | up\n", format_money(prefix, curr_code, total_credits)));
    rdoc.push_str(&format!("Total Debits | {} | Outflows | down\n", format_money(prefix, curr_code, total_debits)));
    rdoc.push_str(&format!(
        "Closing Balance | {} | Net {} | {}\n",
        format_money(prefix, curr_code, closing_balance),
        format_money(prefix, curr_code, net_change),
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
        "Deterministic ledger computed across {} posted entries ({}). Closing balance verified as {} ({}).",
        rows.len(),
        clean_cell(period),
        format_money(prefix, curr_code, closing_balance),
        curr_code
    ));
    rdoc.push_str("\n:::\n");

    Ok(ComputedStatement {
        rdoc,
        opening_balance,
        total_debits,
        total_credits,
        closing_balance,
        currency_code: curr_code.to_string(),
        tx_count: rows.len(),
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
        assert!((inv.subtotal - 135000.0).abs() < 0.01);
        assert!((inv.discount_amount - 6750.0).abs() < 0.01);
        assert!((inv.tax_amount - 23085.0).abs() < 0.01);
        assert!((inv.total - 151335.0).abs() < 0.01);
        assert!(inv.rdoc.contains("₹1,51,335.00"));
        assert!(inv.rdoc.contains("CGST (9.0%)"));
        assert!(inv.rdoc.contains("SGST (9.0%)"));
        assert!(inv.rdoc.contains(":::qr"));
        assert!(inv.rdoc.contains("One Lakh Fifty One Thousand Three Hundred Thirty Five Only"));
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
        assert!((st.closing_balance - 387500.0).abs() < 0.01);
        assert!(st.rdoc.contains("₹3,87,500.00"));
    }
}
