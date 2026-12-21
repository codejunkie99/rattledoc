//! Pure-Rust PDF Security & Cryptographic Signing Engine:
//! 1. Standard PDF AES-128 Password Encryption (ISO 32000-1 V=4, R=4, CFM=/AESV2, 128-bit key)
//!    for bank statements, payslips, and confidential fintech PDFs (`--password` / `--owner-password`).
//! 2. PAdES / PKCS#7 Detached Cryptographic Digital Signatures (`adbe.pkcs7.detached`, RSA + SHA-256)
//!    verifiable by Poppler `pdfsig`, Adobe Acrobat, and GST/fintech portals (`--sign cert.pem key.pem`).

use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use aes::Aes128;
use md5::{Digest as Md5Digest, Md5};
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::{Pkcs1v15Sign, RsaPrivateKey};
use sha2::Sha256;
use std::vec::Vec;

const PDF_PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

#[derive(Clone, Debug)]
pub struct PdfEncryptOptions {
    pub user_password: String,
    pub owner_password: String,
    /// PDF /P permissions bitmask (default: -4 = allow print & copy, require password to open)
    pub permissions: i32,
}

impl PdfEncryptOptions {
    pub fn with_passwords(user_pw: &str, owner_pw: Option<&str>) -> Self {
        let owner = owner_pw
            .filter(|s| !s.is_empty())
            .unwrap_or(if user_pw.is_empty() { "rattledoc-owner" } else { user_pw });
        PdfEncryptOptions {
            user_password: user_pw.to_string(),
            owner_password: owner.to_string(),
            permissions: -4, // Standard R=4 full print/copy permissions once opened with user password
        }
    }
}

pub struct PdfEncryptState {
    pub file_id: [u8; 16],
    pub file_key: [u8; 16],
    pub o_entry: [u8; 32],
    pub u_entry: [u8; 32],
    pub permissions: i32,
}

fn pad_password(pw: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    let b = pw.as_bytes();
    let n = b.len().min(32);
    out[..n].copy_from_slice(&b[..n]);
    if n < 32 {
        out[n..].copy_from_slice(&PDF_PADDING[..32 - n]);
    }
    out
}

/// RC4 stream cipher (used ONLY inside ISO 32000-1 Algorithm 3/5 for O/U key derivation;
/// all document streams and strings are encrypted with AES-128-CBC).
fn rc4_crypt(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s = [0u8; 256];
    for (i, slot) in s.iter_mut().enumerate() {
        *slot = i as u8;
    }
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let mut out = Vec::with_capacity(data.len());
    let (mut i, mut j) = (0u8, 0u8);
    for &byte in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        let k = s[(s[i as usize].wrapping_add(s[j as usize])) as usize];
        out.push(byte ^ k);
    }
    out
}

/// Computes ISO 32000-1 V=4 R=4 (AES-128) encryption parameters (`/O`, `/U`, file key).
pub fn init_pdf_encryption(opts: &PdfEncryptOptions, file_id: [u8; 16]) -> PdfEncryptState {
    // Algorithm 3: Computing the O value (R=4, key length = 16 bytes)
    let owner_padded = pad_password(&opts.owner_password);
    let mut h = Md5::digest(owner_padded);
    for _ in 0..50 {
        h = Md5::digest(&h[..16]);
    }
    let mut o_val = pad_password(&opts.user_password).to_vec();
    for i in 0u8..20 {
        let mut iter_key = [0u8; 16];
        for k in 0..16 {
            iter_key[k] = h[k] ^ i;
        }
        o_val = rc4_crypt(&iter_key, &o_val);
    }
    let mut o_entry = [0u8; 32];
    o_entry.copy_from_slice(&o_val[..32]);

    // Algorithm 2: Computing the 16-byte file encryption key (R=4, EncryptMetadata=true)
    let user_padded = pad_password(&opts.user_password);
    let mut ctx = Md5::new();
    ctx.update(user_padded);
    ctx.update(o_entry);
    ctx.update(opts.permissions.to_le_bytes());
    ctx.update(file_id);
    let mut key_hash = ctx.finalize();
    for _ in 0..50 {
        key_hash = Md5::digest(&key_hash[..16]);
    }
    let mut file_key = [0u8; 16];
    file_key.copy_from_slice(&key_hash[..16]);

    // Algorithm 5: Computing the U value (R=4)
    let mut u_ctx = Md5::new();
    u_ctx.update(PDF_PADDING);
    u_ctx.update(file_id);
    let mut u_val = u_ctx.finalize().to_vec();
    for i in 0u8..20 {
        let mut iter_key = [0u8; 16];
        for k in 0..16 {
            iter_key[k] = file_key[k] ^ i;
        }
        u_val = rc4_crypt(&iter_key, &u_val);
    }
    let mut u_entry = [0u8; 32];
    u_entry[..16].copy_from_slice(&u_val[..16]);
    // Bytes 16..32 are arbitrary padding
    u_entry[16..32].copy_from_slice(&file_id);

    PdfEncryptState {
        file_id,
        file_key,
        o_entry,
        u_entry,
        permissions: opts.permissions,
    }
}

impl PdfEncryptState {
    /// Derives the per-object 16-byte AES-128 key (ISO 32000-1 Algorithm 1 + "sAlT").
    fn object_aes_key(&self, obj_id: u32, gen_num: u16) -> [u8; 16] {
        let mut ctx = Md5::new();
        ctx.update(self.file_key);
        ctx.update([
            (obj_id & 0xFF) as u8,
            ((obj_id >> 8) & 0xFF) as u8,
            ((obj_id >> 16) & 0xFF) as u8,
        ]);
        ctx.update([(gen_num & 0xFF) as u8, ((gen_num >> 8) & 0xFF) as u8]);
        ctx.update(b"sAlT");
        let h = ctx.finalize();
        let mut out = [0u8; 16];
        out.copy_from_slice(&h[..16]);
        out
    }

    /// AES-128-CBC encryption with PKCS#7 padding and prepended 16-byte IV (ISO 32000-1 §7.6.2).
    pub fn encrypt_bytes(&self, obj_id: u32, gen_num: u16, plaintext: &[u8]) -> Vec<u8> {
        let key = self.object_aes_key(obj_id, gen_num);
        let cipher = Aes128::new(GenericArray::from_slice(&key));

        // Deterministic unique IV per (file_id, obj_id, len) so builds stay reproducible yet unique
        let mut iv_ctx = Sha256::new();
        iv_ctx.update(self.file_id);
        iv_ctx.update(obj_id.to_be_bytes());
        iv_ctx.update((plaintext.len() as u64).to_be_bytes());
        let iv_hash = iv_ctx.finalize();
        let mut prev = [0u8; 16];
        prev.copy_from_slice(&iv_hash[..16]);

        let pad_len = 16 - (plaintext.len() % 16);
        let total_padded = plaintext.len() + pad_len;
        let mut out = Vec::with_capacity(16 + total_padded);
        out.extend_from_slice(&prev);

        let mut block = [0u8; 16];
        let mut pos = 0usize;
        while pos < total_padded {
            for j in 0..16 {
                let p = if pos + j < plaintext.len() {
                    plaintext[pos + j]
                } else {
                    pad_len as u8
                };
                block[j] = p ^ prev[j];
            }
            let mut ga = GenericArray::clone_from_slice(&block);
            cipher.encrypt_block(&mut ga);
            prev.copy_from_slice(&ga);
            out.extend_from_slice(&ga);
            pos += 16;
        }
        out
    }

    /// Formats the `/Encrypt` indirect object dictionary (V=4, R=4, AESV2).
    pub fn encrypt_dict_bytes(&self) -> Vec<u8> {
        let o_hex = hex_upper(&self.o_entry);
        let u_hex = hex_upper(&self.u_entry);
        format!(
            "<< /Filter /Standard /V 4 /R 4 /Length 128 \
             /CF << /StdCF << /AuthEvent /DocOpen /CFM /AESV2 /Length 16 >> >> \
             /StmF /StdCF /StrF /StdCF \
             /O <{o_hex}> /U <{u_hex}> /P {} >>",
            self.permissions
        )
        .into_bytes()
    }

    /// Encrypts a PDF indirect object body (both literal/hex strings in its dictionary and any
    /// `stream ... endstream` payload, updating `/Length` cleanly).
    pub fn encrypt_object_body(&self, obj_id: u32, body: &[u8]) -> Vec<u8> {
        if let Some(st_pos) = find_subslice(body, b"\nstream\n") {
            let dict_part = &body[..st_pos];
            let stream_start = st_pos + b"\nstream\n".len();
            let stream_end = find_subslice(&body[stream_start..], b"\nendstream")
                .map(|r| stream_start + r)
                .unwrap_or(body.len());
            let raw_stream = &body[stream_start..stream_end];
            let enc_stream = self.encrypt_bytes(obj_id, 0, raw_stream);

            let enc_dict = self.encrypt_dict_strings(obj_id, dict_part);
            let updated_dict = replace_pdf_length(&enc_dict, enc_stream.len());
            let mut out = Vec::with_capacity(updated_dict.len() + enc_stream.len() + 32);
            out.extend_from_slice(&updated_dict);
            out.extend_from_slice(b"\nstream\n");
            out.extend_from_slice(&enc_stream);
            out.extend_from_slice(b"\nendstream");
            out
        } else {
            self.encrypt_dict_strings(obj_id, body)
        }
    }

    fn encrypt_dict_strings(&self, obj_id: u32, dict: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(dict.len() + 64);
        let n = dict.len();
        let mut i = 0usize;
        while i < n {
            if dict[i] == b'(' {
                // Parse PDF literal string handling escapes & nested parens
                let mut raw = Vec::new();
                let mut depth = 1usize;
                i += 1;
                while i < n && depth > 0 {
                    let b = dict[i];
                    if b == b'\\' && i + 1 < n {
                        i += 1;
                        let esc = dict[i];
                        match esc {
                            b'n' => raw.push(b'\n'),
                            b'r' => raw.push(b'\r'),
                            b't' => raw.push(b'\t'),
                            b'b' => raw.push(0x08),
                            b'f' => raw.push(0x0C),
                            b'(' | b')' | b'\\' => raw.push(esc),
                            _ => raw.push(esc),
                        }
                        i += 1;
                    } else if b == b'(' {
                        depth += 1;
                        raw.push(b);
                        i += 1;
                    } else if b == b')' {
                        depth -= 1;
                        if depth > 0 {
                            raw.push(b);
                        }
                        i += 1;
                    } else {
                        raw.push(b);
                        i += 1;
                    }
                }
                let enc = self.encrypt_bytes(obj_id, 0, &raw);
                out.push(b'<');
                out.extend_from_slice(hex_upper(&enc).as_bytes());
                out.push(b'>');
            } else if dict[i] == b'<' && (i + 1 >= n || dict[i + 1] != b'<') {
                // Hex string `<...>` (not `<<`)
                let start = i + 1;
                let mut end = start;
                while end < n && dict[end] != b'>' {
                    end += 1;
                }
                if end < n {
                    if let Some(raw) = decode_hex(&dict[start..end]) {
                        let enc = self.encrypt_bytes(obj_id, 0, &raw);
                        out.push(b'<');
                        out.extend_from_slice(hex_upper(&enc).as_bytes());
                        out.push(b'>');
                        i = end + 1;
                        continue;
                    }
                }
                out.push(dict[i]);
                i += 1;
            } else {
                out.push(dict[i]);
                i += 1;
            }
        }
        out
    }
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn replace_pdf_length(dict: &[u8], new_len: usize) -> Vec<u8> {
    let tag = b"/Length ";
    if let Some(pos) = find_subslice(dict, tag) {
        let num_start = pos + tag.len();
        let mut num_end = num_start;
        while num_end < dict.len() && dict[num_end].is_ascii_digit() {
            num_end += 1;
        }
        let mut out = Vec::with_capacity(dict.len() + 16);
        out.extend_from_slice(&dict[..num_start]);
        out.extend_from_slice(new_len.to_string().as_bytes());
        out.extend_from_slice(&dict[num_end..]);
        out
    } else {
        dict.to_vec()
    }
}

pub fn hex_upper(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xF) as usize] as char);
    }
    s
}

fn decode_hex(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut nibbles = Vec::with_capacity(bytes.len());
    for &b in bytes {
        if b.is_ascii_whitespace() {
            continue;
        }
        let v = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        };
        nibbles.push(v);
    }
    if nibbles.len() % 2 == 1 {
        nibbles.push(0);
    }
    let mut out = Vec::with_capacity(nibbles.len() / 2);
    for chunk in nibbles.chunks_exact(2) {
        out.push((chunk[0] << 4) | chunk[1]);
    }
    Some(out)
}

pub fn compute_doc_file_id(seed_bytes: &[u8]) -> [u8; 16] {
    let h = Md5::digest(seed_bytes);
    let mut out = [0u8; 16];
    out.copy_from_slice(&h[..16]);
    out
}

// ============================================================================
// PAdES / PKCS#7 Detached Cryptographic PDF Digital Signatures (RSA + SHA-256)
// ============================================================================

#[derive(Clone, Debug)]
pub struct PdfSignOptions {
    pub cert_pem: String,
    pub key_pem: String,
    pub signer_name: String,
    pub reason: String,
    pub location: String,
}

fn pem_to_der(pem: &str) -> Result<Vec<u8>, String> {
    let mut b64 = String::new();
    let mut in_body = false;
    for line in pem.lines() {
        let t = line.trim();
        if t.starts_with("-----BEGIN ") {
            in_body = true;
            continue;
        }
        if t.starts_with("-----END ") {
            break;
        }
        if in_body {
            b64.push_str(t);
        }
    }
    if b64.is_empty() {
        return Err("Invalid PEM: no base64 block found".to_string());
    }
    crate::media::base64_decode(&b64).ok_or_else(|| "Invalid PEM base64 encoding".to_string())
}

// Minimal ASN.1 DER reader & writer for X.509 IssuerAndSerialNumber + RFC 5652 CMS SignedData
fn read_der_tlv(data: &[u8], off: usize) -> Result<(u8, usize, usize, usize), String> {
    if off + 2 > data.len() {
        return Err("Truncated DER TLV".to_string());
    }
    let tag = data[off];
    let first_len = data[off + 1];
    let (val_start, val_len) = if first_len < 0x80 {
        (off + 2, first_len as usize)
    } else {
        let num_bytes = (first_len & 0x7F) as usize;
        if num_bytes == 0 || num_bytes > 4 || off + 2 + num_bytes > data.len() {
            return Err("Invalid DER length".to_string());
        }
        let mut len = 0usize;
        for j in 0..num_bytes {
            len = (len << 8) | (data[off + 2 + j] as usize);
        }
        (off + 2 + num_bytes, len)
    };
    let end = val_start + val_len;
    if end > data.len() {
        return Err("DER TLV exceeds buffer".to_string());
    }
    Ok((tag, val_start, val_len, end))
}

/// Extracts exact raw DER `(serial_number_tlv, issuer_tlv)` from an X.509 certificate DER.
fn extract_x509_issuer_and_serial(cert_der: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    // Certificate ::= SEQUENCE { tbsCertificate TBSCertificate, ... }
    let (t0, v0, _, _) = read_der_tlv(cert_der, 0)?;
    if t0 != 0x30 {
        return Err("X.509 certificate must start with SEQUENCE".to_string());
    }
    let (t_tbs, tbs_start, _, tbs_end) = read_der_tlv(cert_der, v0)?;
    if t_tbs != 0x30 {
        return Err("X.509 TBSCertificate must be SEQUENCE".to_string());
    }
    let mut p = tbs_start;
    // Optional [0] EXPLICIT version (tag 0xA0)
    let (tag1, _, _, end1) = read_der_tlv(cert_der, p)?;
    if tag1 == 0xA0 {
        p = end1;
    }
    // serialNumber INTEGER (tag 0x02)
    let serial_start = p;
    let (tag_ser, _, _, serial_end) = read_der_tlv(cert_der, p)?;
    if tag_ser != 0x02 {
        return Err("X.509 serialNumber must be INTEGER".to_string());
    }
    let serial_tlv = cert_der[serial_start..serial_end].to_vec();
    p = serial_end;

    // signature AlgorithmIdentifier (SEQUENCE)
    let (_, _, _, alg_end) = read_der_tlv(cert_der, p)?;
    p = alg_end;

    // issuer Name (SEQUENCE)
    let issuer_start = p;
    let (tag_iss, _, _, issuer_end) = read_der_tlv(cert_der, p)?;
    if tag_iss != 0x30 || issuer_end > tbs_end {
        return Err("X.509 issuer must be SEQUENCE".to_string());
    }
    let issuer_tlv = cert_der[issuer_start..issuer_end].to_vec();
    Ok((serial_tlv, issuer_tlv))
}

fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len() + 6);
    out.push(tag);
    let len = content.len();
    if len < 0x80 {
        out.push(len as u8);
    } else if len <= 0xFF {
        out.push(0x81);
        out.push(len as u8);
    } else if len <= 0xFFFF {
        out.push(0x82);
        out.push((len >> 8) as u8);
        out.push((len & 0xFF) as u8);
    } else {
        out.push(0x83);
        out.push((len >> 16) as u8);
        out.push(((len >> 8) & 0xFF) as u8);
        out.push((len & 0xFF) as u8);
    }
    out.extend_from_slice(content);
    out
}

fn der_seq(parts: &[&[u8]]) -> Vec<u8> {
    let mut buf = Vec::new();
    for p in parts {
        buf.extend_from_slice(p);
    }
    der_tlv(0x30, &buf)
}

fn der_set(parts: &[&[u8]]) -> Vec<u8> {
    let mut buf = Vec::new();
    for p in parts {
        buf.extend_from_slice(p);
    }
    der_tlv(0x31, &buf)
}

/// Builds a detached RFC 5652 CMS `SignedData` PKCS#7 signature (SHA-256 + RSA PKCS#1 v1.5)
/// over the SHA-256 digest of the PDF byte ranges.
pub fn build_pkcs7_detached_signature(
    doc_sha256: &[u8; 32],
    cert_pem: &str,
    key_pem: &str,
) -> Result<Vec<u8>, String> {
    let cert_der = pem_to_der(cert_pem)?;
    let (serial_tlv, issuer_tlv) = extract_x509_issuer_and_serial(&cert_der)?;

    let private_key = RsaPrivateKey::from_pkcs8_pem(key_pem)
        .or_else(|_| RsaPrivateKey::from_pkcs1_pem(key_pem))
        .map_err(|e| format!("Failed to parse RSA private key PEM: {e}"))?;

    // Standard DER OIDs
    // 1.2.840.113549.1.7.2 = signedData
    let oid_signed_data: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02];
    // 1.2.840.113549.1.7.1 = data
    let oid_data: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x01];
    // 2.16.840.1.101.3.4.2.1 = sha256
    let oid_sha256: &[u8] = &[0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
    // 1.2.840.113549.1.1.1 = rsaEncryption
    let oid_rsa_enc: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01];
    // 1.2.840.113549.1.9.3 = contentType
    let oid_content_type: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x03];
    // 1.2.840.113549.1.9.4 = messageDigest
    let oid_msg_digest: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x04];
    let der_null: &[u8] = &[0x05, 0x00];
    let der_int_1: &[u8] = &[0x02, 0x01, 0x01];

    let alg_sha256 = der_seq(&[oid_sha256, der_null]);
    let alg_rsa = der_seq(&[oid_rsa_enc, der_null]);

    // SignedAttributes: contentType + messageDigest
    let attr_ct = der_seq(&[oid_content_type, &der_set(&[oid_data])]);
    let attr_md = der_seq(&[oid_msg_digest, &der_set(&[&der_tlv(0x04, doc_sha256)])]);
    // Per RFC 5652 §5.4: digest of SignedAttributes is computed with EXPLICIT SET OF tag (0x31)
    let mut signed_attrs_inner = Vec::new();
    // DER SET OF orders elements lexicographically
    if attr_ct <= attr_md {
        signed_attrs_inner.extend_from_slice(&attr_ct);
        signed_attrs_inner.extend_from_slice(&attr_md);
    } else {
        signed_attrs_inner.extend_from_slice(&attr_md);
        signed_attrs_inner.extend_from_slice(&attr_ct);
    }
    let signed_attrs_for_digest = der_tlv(0x31, &signed_attrs_inner);
    let signed_attrs_implicit = der_tlv(0xA0, &signed_attrs_inner);

    // Sign SHA-256(signed_attrs_for_digest) with RSA PKCS#1 v1.5
    let attrs_digest = Sha256::digest(&signed_attrs_for_digest);
    let sig_bytes = private_key
        .sign(Pkcs1v15Sign::new::<Sha256>(), &attrs_digest)
        .map_err(|e| format!("RSA signing failed: {e}"))?;

    let issuer_and_serial = der_seq(&[&issuer_tlv, &serial_tlv]);
    let signer_info = der_seq(&[
        der_int_1,
        &issuer_and_serial,
        &alg_sha256,
        &signed_attrs_implicit,
        &alg_rsa,
        &der_tlv(0x04, &sig_bytes),
    ]);

    let digest_algs = der_set(&[&alg_sha256]);
    let encap_content = der_seq(&[oid_data]);
    let certs_implicit = der_tlv(0xA0, &cert_der);
    let signer_infos = der_set(&[&signer_info]);

    let signed_data = der_seq(&[
        der_int_1,
        &digest_algs,
        &encap_content,
        &certs_implicit,
        &signer_infos,
    ]);

    let content_info = der_seq(&[oid_signed_data, &der_tlv(0xA0, &signed_data)]);
    Ok(content_info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes128_pdf_encryption_roundtrip_structure() {
        let opts = PdfEncryptOptions::with_passwords("user123", Some("owner456"));
        let fid = compute_doc_file_id(b"rattledoc-test-seed");
        let st = init_pdf_encryption(&opts, fid);
        let enc = st.encrypt_bytes(5, 0, b"Hello encrypted PDF stream!");
        // 16-byte IV + 32-byte padded ciphertext (27 bytes -> 32 bytes PKCS#7)
        assert_eq!(enc.len(), 48);
        let dict = String::from_utf8(st.encrypt_dict_bytes()).unwrap();
        assert!(dict.contains("/CFM /AESV2"));
        assert!(dict.contains("/V 4 /R 4"));
    }
}
