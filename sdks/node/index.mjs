import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));

function findBinary(explicit) {
  if (explicit) return explicit;
  if (process.env.RATTLEDOC_BIN && existsSync(process.env.RATTLEDOC_BIN)) {
    return process.env.RATTLEDOC_BIN;
  }
  const candidates = [
    resolve(__dirname, "../../rust-engine/target/release/rattledoc"),
    resolve(__dirname, "../../rust-engine/target/debug/rattledoc"),
  ];
  for (const p of candidates) {
    if (existsSync(p)) return p;
  }
  return "rattledoc";
}

export class RattleDoc {
  constructor(options = {}) {
    this.baseUrl = options.baseUrl ? options.baseUrl.replace(/\/+$/, "") : null;
    this.apiKey = options.apiKey || null;
    this.binary = this.baseUrl ? null : findBinary(options.binary);
  }

  static http(baseUrl, apiKey) {
    return new RattleDoc({ baseUrl, apiKey });
  }

  async _httpPost(path, payload) {
    const headers = { "Content-Type": "application/json" };
    if (this.apiKey) headers["Authorization"] = `Bearer ${this.apiKey}`;
    const res = await fetch(`${this.baseUrl}${path}`, {
      method: "POST",
      headers,
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      throw new Error(`RattleDoc HTTP ${res.status}: ${await res.text()}`);
    }
    return Buffer.from(await res.arrayBuffer());
  }

  _runCli(flag, inputText, opts = {}) {
    const outArg = opts.outputPath ? String(opts.outputPath) : "-";
    const args = [flag, "-", outArg];
    let tmpDir = null;
    try {
      if (opts.data !== undefined) {
        tmpDir = mkdtempSync(join(tmpdir(), "rd-node-"));
        const dataFile = join(tmpDir, "data.json");
        writeFileSync(dataFile, JSON.stringify(opts.data), "utf8");
        args.push("--data", dataFile);
      }
      if (opts.toc) args.push("--toc");
      if (opts.theme) args.push("--theme", opts.theme);
      if (opts.page) args.push("--page", opts.page);
      if (opts.font) args.push("--font", opts.font);
      if (opts.watermark) args.push("--watermark", opts.watermark);
      if (opts.password) args.push("--password", opts.password);
      if (opts.pdfa3) args.push("--pdfa3");
      if (opts.facturx) args.push("--facturx");
      const stdout = execFileSync(this.binary, args, {
        input: Buffer.from(inputText, "utf8"),
        maxBuffer: 64 * 1024 * 1024,
      });
      return opts.outputPath ? readFileSync(opts.outputPath) : stdout;
    } finally {
      if (tmpDir) rmSync(tmpDir, { recursive: true, force: true });
    }
  }

  async renderMarkdown(markdown, opts = {}) {
    if (this.baseUrl) {
      const pdf = await this._httpPost("/v1/render/markdown", {
        markdown,
        toc: opts.toc,
        data: opts.data,
        theme: opts.theme,
        page: opts.page,
        font: opts.font,
        watermark: opts.watermark,
        password: opts.password,
      });
      if (opts.outputPath) writeFileSync(opts.outputPath, pdf);
      return pdf;
    }
    return this._runCli("--md", markdown, opts);
  }

  async renderPdf(rdoc, opts = {}) {
    if (this.baseUrl) {
      const pdf = await this._httpPost("/v1/render/pdf", {
        rdoc,
        theme: opts.theme,
        page: opts.page,
        font: opts.font,
        watermark: opts.watermark,
        password: opts.password,
      });
      if (opts.outputPath) writeFileSync(opts.outputPath, pdf);
      return pdf;
    }
    return this._runCli("--pdf", rdoc, opts);
  }

  async renderHtml(html, opts = {}) {
    if (this.baseUrl) {
      const pdf = await this._httpPost("/v1/render/html", {
        html,
        data: opts.data,
        theme: opts.theme,
        page: opts.page,
        font: opts.font,
        watermark: opts.watermark,
        password: opts.password,
      });
      if (opts.outputPath) writeFileSync(opts.outputPath, pdf);
      return pdf;
    }
    return this._runCli("--html", html, opts);
  }

  async renderInvoice(invoice, opts = {}) {
    if (this.baseUrl) {
      const pdf = await this._httpPost("/v1/render/invoice", {
        ...invoice,
        font: opts.font,
        watermark: opts.watermark,
      });
      if (opts.outputPath) writeFileSync(opts.outputPath, pdf);
      return pdf;
    }
    return this._runCli("--invoice-json", JSON.stringify(invoice), opts);
  }

  async renderStatement(statement, opts = {}) {
    if (this.baseUrl) {
      const pdf = await this._httpPost("/v1/render/statement", { ...statement, font: opts.font });
      if (opts.outputPath) writeFileSync(opts.outputPath, pdf);
      return pdf;
    }
    return this._runCli("--statement-json", JSON.stringify(statement), opts);
  }

  async renderReport(report, opts = {}) {
    if (this.baseUrl) {
      const pdf = await this._httpPost("/v1/render/report", { ...report, font: opts.font });
      if (opts.outputPath) writeFileSync(opts.outputPath, pdf);
      return pdf;
    }
    return this._runCli("--report-json", JSON.stringify(report), opts);
  }

  mergePdfs(pdfPaths, outPath) {
    execFileSync(this.binary, ["--merge", ...pdfPaths.map(String), String(outPath)]);
    return readFileSync(outPath);
  }

  batchInvoices(invoices, outDir, opts = {}) {
    const ndjson = invoices.map((i) => JSON.stringify(i)).join("\n") + "\n";
    const args = ["--batch-invoices", "-", String(outDir)];
    if (opts.font) args.push("--font", opts.font);
    const out = execFileSync(this.binary, args, {
      input: Buffer.from(ndjson, "utf8"),
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    });
    return JSON.parse(out);
  }
}

export default RattleDoc;
