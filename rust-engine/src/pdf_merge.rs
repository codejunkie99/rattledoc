//! Pure-Rust ISO 32000-1 PDF Packet Merger (`merge_pdfs`).
//! Merges multiple PDF byte streams (e.g. generated GST Invoice + static Terms & Conditions +
//! Delivery Challan) into a single valid, `qpdf --check`-clean multi-page PDF without external tools.

use std::collections::{BTreeMap, HashMap};
use std::vec::Vec;

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Extracts all indirect `N G obj ... endobj` objects from a PDF byte slice.
fn parse_pdf_objects(pdf: &[u8]) -> Result<BTreeMap<u32, Vec<u8>>, String> {
    if !pdf.starts_with(b"%PDF-") {
        return Err("Input is not a valid PDF (missing %PDF- header)".to_string());
    }
    let mut objs: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    let n = pdf.len();
    let mut i = 0usize;

    while i < n {
        // Seek line start or whitespace before `<digits> <digits> obj`
        if pdf[i].is_ascii_digit() && (i == 0 || pdf[i - 1] == b'\n' || pdf[i - 1] == b'\r') {
            let num_s = i;
            while i < n && pdf[i].is_ascii_digit() {
                i += 1;
            }
            if i < n && pdf[i] == b' ' {
                let obj_num: u32 = std::str::from_utf8(&pdf[num_s..i])
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let mut j = i + 1;
                let gen_s = j;
                while j < n && pdf[j].is_ascii_digit() {
                    j += 1;
                }
                if obj_num > 0 && j > gen_s && j + 4 <= n && &pdf[j..j + 4] == b" obj" {
                    let mut body_s = j + 4;
                    while body_s < n && (pdf[body_s] == b'\r' || pdf[body_s] == b'\n' || pdf[body_s] == b' ') {
                        body_s += 1;
                    }
                    // Find matching `endobj` (skipping over `stream ... endstream` safely)
                    let mut scan = body_s;
                    let mut body_e = None;
                    while scan < n {
                        if let Some(eo_rel) = find_subslice(&pdf[scan..], b"endobj") {
                            let eo = scan + eo_rel;
                            // Check if a `stream` starts before `eo`
                            if let Some(st_rel) = find_subslice(&pdf[scan..eo], b"stream") {
                                let st = scan + st_rel;
                                let after_st = st + 6;
                                let is_stream_kw = (st == body_s || pdf[st - 1] == b'\n' || pdf[st - 1] == b'\r' || pdf[st - 1] == b'>')
                                    && after_st < n
                                    && (pdf[after_st] == b'\n' || pdf[after_st] == b'\r');
                                if is_stream_kw {
                                    if let Some(es_rel) = find_subslice(&pdf[after_st..], b"endstream") {
                                        scan = after_st + es_rel + 9;
                                        continue;
                                    }
                                }
                            }
                            body_e = Some(eo);
                            break;
                        } else {
                            break;
                        }
                    }
                    if let Some(mut be) = body_e {
                        while be > body_s && (pdf[be - 1] == b'\n' || pdf[be - 1] == b'\r' || pdf[be - 1] == b' ') {
                            be -= 1;
                        }
                        objs.insert(obj_num, pdf[body_s..be].to_vec());
                        i = be + 6;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    if objs.is_empty() {
        return Err("No indirect PDF objects found".to_string());
    }
    Ok(objs)
}

fn find_ref_after(dict: &[u8], key: &[u8]) -> Option<u32> {
    let pos = find_subslice(dict, key)?;
    let mut i = pos + key.len();
    while i < dict.len() && dict[i].is_ascii_whitespace() {
        i += 1;
    }
    let s = i;
    while i < dict.len() && dict[i].is_ascii_digit() {
        i += 1;
    }
    if i == s {
        return None;
    }
    std::str::from_utf8(&dict[s..i]).ok()?.parse::<u32>().ok()
}

fn parse_kids_refs(dict: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let Some(pos) = find_subslice(dict, b"/Kids") else { return out };
    let Some(lb_rel) = dict[pos..].iter().position(|&b| b == b'[') else { return out };
    let start = pos + lb_rel + 1;
    let Some(rb_rel) = dict[start..].iter().position(|&b| b == b']') else { return out };
    let slice = &dict[start..start + rb_rel];
    let mut i = 0usize;
    while i < slice.len() {
        if slice[i].is_ascii_digit() {
            let ns = i;
            while i < slice.len() && slice[i].is_ascii_digit() {
                i += 1;
            }
            let num: u32 = std::str::from_utf8(&slice[ns..i]).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
            let mut j = i;
            while j < slice.len() && slice[j].is_ascii_whitespace() { j += 1; }
            let gs = j;
            while j < slice.len() && slice[j].is_ascii_digit() { j += 1; }
            while j < slice.len() && slice[j].is_ascii_whitespace() { j += 1; }
            if num > 0 && j > gs && j < slice.len() && slice[j] == b'R' {
                out.push(num);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn collect_leaf_pages(objs: &BTreeMap<u32, Vec<u8>>, node_id: u32, out: &mut Vec<u32>, depth: usize) {
    if depth > 32 {
        return;
    }
    let Some(body) = objs.get(&node_id) else { return };
    if find_subslice(body, b"/Type /Pages").is_some() || find_subslice(body, b"/Type/Pages").is_some() {
        for kid in parse_kids_refs(body) {
            collect_leaf_pages(objs, kid, out, depth + 1);
        }
    } else if find_subslice(body, b"/Type /Page").is_some() || find_subslice(body, b"/Type/Page").is_some() {
        out.push(node_id);
    }
}

/// Rewrites every `M 0 R` indirect reference inside PDF dictionary/array bytes (never touching
/// binary `stream ... endstream` payloads or literal strings).
fn remap_refs_in_dict(dict: &[u8], remap: &HashMap<u32, u32>) -> Vec<u8> {
    let mut out = Vec::with_capacity(dict.len() + 32);
    let n = dict.len();
    let mut i = 0usize;
    while i < n {
        // Copy literal strings `(...)` verbatim
        if dict[i] == b'(' {
            let mut depth = 1usize;
            out.push(dict[i]);
            i += 1;
            while i < n && depth > 0 {
                let b = dict[i];
                out.push(b);
                if b == b'\\' && i + 1 < n {
                    i += 1;
                    out.push(dict[i]);
                } else if b == b'(' {
                    depth += 1;
                } else if b == b')' {
                    depth -= 1;
                }
                i += 1;
            }
            continue;
        }
        // Match `<digits> <digits> R` at token boundary
        let at_boundary = i == 0
            || matches!(dict[i - 1], b' ' | b'\n' | b'\r' | b'\t' | b'[' | b'/' | b'<' | b'>');
        if at_boundary && dict[i].is_ascii_digit() {
            let ns = i;
            let mut j = i;
            while j < n && dict[j].is_ascii_digit() {
                j += 1;
            }
            if j < n && dict[j] == b' ' {
                let mut k = j + 1;
                let gs = k;
                while k < n && dict[k].is_ascii_digit() {
                    k += 1;
                }
                if k > gs && k + 1 < n && dict[k] == b' ' && dict[k + 1] == b'R' {
                    let after_r = k + 2;
                    let end_boundary = after_r >= n
                        || matches!(
                            dict[after_r],
                            b' ' | b'\n' | b'\r' | b'\t' | b']' | b'>' | b'/' | b'['
                        );
                    if end_boundary {
                        if let Ok(old_id) = std::str::from_utf8(&dict[ns..j]).unwrap_or("").parse::<u32>() {
                            if let Some(&new_id) = remap.get(&old_id) {
                                out.extend_from_slice(new_id.to_string().as_bytes());
                                out.extend_from_slice(&dict[j..after_r]);
                                i = after_r;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        out.push(dict[i]);
        i += 1;
    }
    out
}

fn remap_object_body(body: &[u8], remap: &HashMap<u32, u32>, is_page: bool) -> Vec<u8> {
    let mut dict_remapped = if let Some(st_pos) = find_subslice(body, b"\nstream\n") {
        let d = remap_refs_in_dict(&body[..st_pos], remap);
        let mut combined = Vec::with_capacity(d.len() + body.len() - st_pos);
        combined.extend_from_slice(&d);
        combined.extend_from_slice(&body[st_pos..]);
        combined
    } else if let Some(st_pos) = find_subslice(body, b"\r\nstream\r\n") {
        let d = remap_refs_in_dict(&body[..st_pos], remap);
        let mut combined = Vec::with_capacity(d.len() + body.len() - st_pos);
        combined.extend_from_slice(&d);
        combined.extend_from_slice(&body[st_pos..]);
        combined
    } else {
        remap_refs_in_dict(body, remap)
    };

    if is_page {
        // Rewrite `/Parent X 0 R` -> `/Parent 2 0 R`
        if let Some(p_pos) = find_subslice(&dict_remapped, b"/Parent") {
            let mut k = p_pos + 7;
            while k < dict_remapped.len() && dict_remapped[k].is_ascii_whitespace() {
                k += 1;
            }
            let mut end = k;
            while end < dict_remapped.len() && dict_remapped[end] != b'R' {
                end += 1;
            }
            if end < dict_remapped.len() && dict_remapped[end] == b'R' {
                let mut patched = Vec::with_capacity(dict_remapped.len() + 8);
                patched.extend_from_slice(&dict_remapped[..p_pos]);
                patched.extend_from_slice(b"/Parent 2 0 R");
                patched.extend_from_slice(&dict_remapped[end + 1..]);
                dict_remapped = patched;
            }
        }
    }
    dict_remapped
}

/// Merges 2 or more PDF byte buffers into a single clean, spec-compliant PDF 1.4 packet.
pub fn merge_pdfs(inputs: &[&[u8]]) -> Result<Vec<u8>, String> {
    if inputs.is_empty() {
        return Err("merge_pdfs requires at least one input PDF".to_string());
    }
    if inputs.len() == 1 {
        return Ok(inputs[0].to_vec());
    }

    let mut merged_objs: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut merged_page_ids: Vec<u32> = Vec::new();
    let mut next_id: u32 = 3; // 1 = Catalog, 2 = Pages

    for (doc_idx, pdf_bytes) in inputs.iter().enumerate() {
        let objs = parse_pdf_objects(pdf_bytes)
            .map_err(|e| format!("PDF #{}: {e}", doc_idx + 1))?;

        // Find Catalog & root Pages
        let catalog_id = objs
            .iter()
            .find(|(_, b)| find_subslice(b, b"/Type /Catalog").is_some() || find_subslice(b, b"/Type/Catalog").is_some())
            .map(|(&id, _)| id)
            .ok_or_else(|| format!("PDF #{}: missing /Catalog", doc_idx + 1))?;
        let pages_root_id = find_ref_after(&objs[&catalog_id], b"/Pages")
            .ok_or_else(|| format!("PDF #{}: missing /Pages reference", doc_idx + 1))?;

        let mut leaf_pages = Vec::new();
        collect_leaf_pages(&objs, pages_root_id, &mut leaf_pages, 0);
        if leaf_pages.is_empty() {
            return Err(format!("PDF #{}: no /Page objects found", doc_idx + 1));
        }

        // Assign fresh sequential IDs to every non-Catalog, non-Pages object in this PDF
        let mut remap: HashMap<u32, u32> = HashMap::new();
        for (&old_id, body) in &objs {
            let is_cat = old_id == catalog_id;
            let is_pages_node = find_subslice(body, b"/Type /Pages").is_some()
                || find_subslice(body, b"/Type/Pages").is_some();
            if is_cat || is_pages_node {
                continue;
            }
            remap.insert(old_id, next_id);
            next_id += 1;
        }

        for &old_p in &leaf_pages {
            if let Some(&new_p) = remap.get(&old_p) {
                merged_page_ids.push(new_p);
            }
        }

        for (&old_id, body) in &objs {
            if let Some(&new_id) = remap.get(&old_id) {
                let is_page = leaf_pages.contains(&old_id);
                let new_body = remap_object_body(body, &remap, is_page);
                merged_objs.push((new_id, new_body));
            }
        }
    }

    let kids_str: Vec<String> = merged_page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    let mut all_objs: Vec<(u32, Vec<u8>)> = Vec::with_capacity(merged_objs.len() + 2);
    all_objs.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    all_objs.push((
        2,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids_str.join(" "),
            merged_page_ids.len()
        )
        .into_bytes(),
    ));
    all_objs.extend(merged_objs);
    all_objs.sort_by_key(|(id, _)| *id);

    let total_objs = (next_id as usize).max(all_objs.len() + 1);
    let mut pdf = Vec::with_capacity(32768);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize; total_objs];
    for (id, body) in &all_objs {
        offsets[*id as usize] = pdf.len();
        pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }

    let xref_off = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {total_objs}\n0000000000 65535 f \n").as_bytes());
    for off in offsets.iter().take(total_objs).skip(1) {
        pdf.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n")
            .as_bytes(),
    );
    Ok(pdf)
}
