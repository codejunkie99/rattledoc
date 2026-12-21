export interface RattleDocOptions {
  binary?: string;
  baseUrl?: string;
  apiKey?: string;
}

export interface RenderOptions {
  toc?: boolean;
  theme?: string;
  page?: string;
  data?: Record<string, unknown>;
  font?: string;
  watermark?: string;
  password?: string;
  pdfa3?: boolean;
  facturx?: boolean;
  outputPath?: string;
}

export interface BatchResult {
  ok: boolean;
  count: number;
  threads: number;
  elapsed_ms: number;
  pdfs_per_sec: number;
  out_dir: string;
}

export class RattleDoc {
  constructor(options?: RattleDocOptions);
  static http(baseUrl: string, apiKey?: string): RattleDoc;
  renderMarkdown(markdown: string, opts?: RenderOptions): Promise<Buffer>;
  renderPdf(rdoc: string, opts?: RenderOptions): Promise<Buffer>;
  renderHtml(html: string, opts?: RenderOptions): Promise<Buffer>;
  renderInvoice(invoice: Record<string, unknown>, opts?: RenderOptions): Promise<Buffer>;
  renderStatement(statement: Record<string, unknown>, opts?: RenderOptions): Promise<Buffer>;
  renderReport(report: Record<string, unknown>, opts?: RenderOptions): Promise<Buffer>;
  mergePdfs(pdfPaths: string[], outPath: string): Buffer;
  batchInvoices(
    invoices: Record<string, unknown>[],
    outDir: string,
    opts?: { font?: string }
  ): BatchResult;
}

export default RattleDoc;
