import Cocoa
import WebKit

/// Native macOS Desktop Window Host for RattleDoc (Zero localhost, Zero TCP ports, Zero Docker).
/// Uses NSVisualEffectView (.behindWindow) + transparent WKWebView + custom `rattledoc://` scheme
/// + WKScriptMessageHandlerWithReply bridging directly over pipes to the bundled native `rattledoc-bin`.

final class RattleDocSchemeHandler: NSObject, WKURLSchemeHandler {
    private let binURL: URL
    private let pdfLock = NSLock()
    private var latestPdf: Data = Data()

    init(binURL: URL) {
        self.binURL = binURL
        super.init()
    }

    func setLatestPdf(_ data: Data) {
        pdfLock.lock()
        latestPdf = data
        pdfLock.unlock()
    }

    private func getLatestPdf() -> Data {
        pdfLock.lock()
        let copy = latestPdf
        pdfLock.unlock()
        return copy
    }

    private func loadAsset(_ name: String) -> Data {
        let proc = Process()
        proc.executableURL = binURL
        proc.arguments = ["--asset", name]
        let pipe = Pipe()
        proc.standardOutput = pipe
        proc.standardError = FileHandle.nullDevice
        do {
            try proc.run()
            let data = pipe.fileHandleForReading.readDataToEndOfFile()
            proc.waitUntilExit()
            return data
        } catch {
            return Data()
        }
    }

    func webView(_ webView: WKWebView, start urlSchemeTask: WKURLSchemeTask) {
        guard let url = urlSchemeTask.request.url else {
            urlSchemeTask.didFailWithError(NSError(domain: "RattleDoc", code: 400))
            return
        }
        let path = url.path

        let data: Data
        let mime: String
        switch path {
        case "", "/", "/index.html":
            data = loadAsset("index.html")
            mime = "text/html; charset=utf-8"
        case "/icon.png":
            data = loadAsset("icon.png")
            mime = "image/png"
        case "/favicon.png":
            data = loadAsset("favicon.png")
            mime = "image/png"
        case "/inter.woff2":
            data = loadAsset("inter.woff2")
            mime = "font/woff2"
        case "/preview.pdf":
            data = getLatestPdf()
            mime = "application/pdf"
        default:
            data = Data("Not Found".utf8)
            mime = "text/plain"
        }

        let headers: [String: String] = [
            "Content-Type": mime,
            "Content-Length": "\(data.count)",
            "Cache-Control": "no-store"
        ]
        if let resp = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: headers) {
            urlSchemeTask.didReceive(resp)
        }
        urlSchemeTask.didReceive(data)
        urlSchemeTask.didFinish()
    }

    func webView(_ webView: WKWebView, stop urlSchemeTask: WKURLSchemeTask) {}
}

final class RattleDocBridge: NSObject, WKScriptMessageHandlerWithReply {
    private let binURL: URL
    private let schemeHandler: RattleDocSchemeHandler
    private let workQueue = DispatchQueue(label: "dev.codejunkie99.rattledoc.rpc", qos: .userInitiated, attributes: .concurrent)

    init(binURL: URL, schemeHandler: RattleDocSchemeHandler) {
        self.binURL = binURL
        self.schemeHandler = schemeHandler
        super.init()
    }

    private func runRpc(path: String, body: String) -> String {
        let proc = Process()
        proc.executableURL = binURL
        proc.arguments = ["--rpc", path]
        let inPipe = Pipe()
        let outPipe = Pipe()
        proc.standardInput = inPipe
        proc.standardOutput = outPipe
        proc.standardError = FileHandle.nullDevice
        do {
            try proc.run()
            if !body.isEmpty, let bytes = body.data(using: .utf8) {
                inPipe.fileHandleForWriting.write(bytes)
            }
            try? inPipe.fileHandleForWriting.close()
            let data = outPipe.fileHandleForReading.readDataToEndOfFile()
            proc.waitUntilExit()
            return String(data: data, encoding: .utf8) ?? "{\"error\":\"Empty RPC output\"}"
        } catch {
            return "{\"error\":\"Failed to invoke native RattleDoc binary\"}"
        }
    }

    func userContentController(
        _ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage,
        replyHandler: @escaping (Any?, String?) -> Void
    ) {
        guard let dict = message.body as? [String: Any],
              let op = dict["op"] as? String else {
            replyHandler(nil, "Invalid bridge message")
            return
        }

        if op == "quit" {
            replyHandler("{\"ok\":true}", nil)
            DispatchQueue.main.async { NSApplication.shared.terminate(nil) }
            return
        }

        if op == "save" {
            let filename = (dict["filename"] as? String) ?? "document.pdf"
            let b64 = (dict["base64"] as? String) ?? ""
            let rawText = dict["text"] as? String
            DispatchQueue.main.async {
                let panel = NSSavePanel()
                panel.nameFieldStringValue = filename
                panel.canCreateDirectories = true
                let result = panel.runModal()
                if result == .OK, let dest = panel.url {
                    do {
                        if let t = rawText {
                            try t.write(to: dest, atomically: true, encoding: .utf8)
                        } else if let data = Data(base64Encoded: b64) {
                            try data.write(to: dest, options: .atomic)
                        }
                        replyHandler("{\"saved\":true}", nil)
                    } catch {
                        replyHandler("{\"saved\":false,\"error\":\"Write failed\"}", nil)
                    }
                } else {
                    replyHandler("{\"saved\":false,\"cancelled\":true}", nil)
                }
            }
            return
        }

        if op == "rpc" {
            let path = (dict["path"] as? String) ?? "/api/status"
            let body = (dict["body"] as? String) ?? ""
            workQueue.async {
                let outJson = self.runRpc(path: path, body: body)
                if path == "/api/render/pdf",
                   let jsonData = outJson.data(using: .utf8),
                   let parsed = try? JSONSerialization.jsonObject(with: jsonData) as? [String: Any],
                   let pdfB64 = parsed["pdf_base64"] as? String,
                   let pdfData = Data(base64Encoded: pdfB64) {
                    self.schemeHandler.setLatestPdf(pdfData)
                }
                DispatchQueue.main.async {
                    replyHandler(outJson, nil)
                }
            }
            return
        }

        replyHandler(nil, "Unknown bridge op")
    }
}

final class TitlebarDragView: NSView {
    override func mouseDown(with event: NSEvent) {
        if event.clickCount == 2 {
            window?.performZoom(nil)
        } else {
            window?.performDrag(with: event)
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, WKUIDelegate, WKNavigationDelegate {
    var window: NSWindow!
    var webView: WKWebView!
    private var schemeHandler: RattleDocSchemeHandler?
    private var bridge: RattleDocBridge?
    private var pendingFileURL: URL?
    private var isPageLoaded = false

    private func nativeBinURL() -> URL {
        let exeDir = Bundle.main.executableURL!.deletingLastPathComponent()
        return exeDir.appendingPathComponent("rattledoc-bin")
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        setupMenus()

        let binURL = nativeBinURL()
        let handler = RattleDocSchemeHandler(binURL: binURL)
        let msgBridge = RattleDocBridge(binURL: binURL, schemeHandler: handler)
        self.schemeHandler = handler
        self.bridge = msgBridge

        let config = WKWebViewConfiguration()
        config.setURLSchemeHandler(handler, forURLScheme: "rattledoc")
        config.userContentController.addScriptMessageHandler(msgBridge, contentWorld: .page, name: "rattledoc")

        let bootScript = WKUserScript(
            source: "window.__RATTLEDOC_NATIVE_MACOS__ = true;",
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        )
        config.userContentController.addUserScript(bootScript)

        let rect = NSRect(x: 0, y: 0, width: 1420, height: 890)
        window = NSWindow(
            contentRect: rect,
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = "RattleDoc"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isMovableByWindowBackground = false
        window.isOpaque = false
        window.backgroundColor = .clear
        window.minSize = NSSize(width: 960, height: 640)
        window.center()
        window.delegate = self

        let vibrancy = NSVisualEffectView(frame: rect)
        vibrancy.autoresizingMask = [.width, .height]
        vibrancy.material = .underWindowBackground
        vibrancy.blendingMode = .behindWindow
        vibrancy.state = .active

        webView = WKWebView(frame: rect, configuration: config)
        webView.autoresizingMask = [.width, .height]
        webView.uiDelegate = self
        webView.navigationDelegate = self
        webView.setValue(false, forKey: "drawsBackground")

        // Dedicated 28px top titlebar drag strip (right of traffic lights) so clicking/selecting inside the app never drags the window
        let dragStrip = TitlebarDragView(frame: NSRect(x: 78, y: rect.height - 28, width: rect.width - 78, height: 28))
        dragStrip.autoresizingMask = [.width, .minYMargin]

        vibrancy.addSubview(webView)
        vibrancy.addSubview(dragStrip)
        window.contentView = vibrancy

        if let url = URL(string: "rattledoc://app/index.html") {
            webView.load(URLRequest(url: url))
        }

        window.makeKeyAndOrderFront(nil)
        NSApplication.shared.activate(ignoringOtherApps: true)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        isPageLoaded = true
        if let pending = pendingFileURL {
            pendingFileURL = nil
            openFileInWebView(pending)
        }
    }

    // Enable native macOS file picker for <input type="file"> (logo upload & open .rdoc)
    func webView(
        _ webView: WKWebView,
        runOpenPanelWith parameters: WKOpenPanelParameters,
        initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping ([URL]?) -> Void
    ) {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = parameters.allowsMultipleSelection
        panel.canChooseDirectories = parameters.allowsDirectories
        panel.canChooseFiles = true
        panel.beginSheetModal(for: window) { response in
            completionHandler(response == .OK ? panel.urls : nil)
        }
    }

    private func openFileInWebView(_ fileURL: URL) {
        guard let content = try? String(contentsOf: fileURL, encoding: .utf8) else { return }
        let name = fileURL.deletingPathExtension().lastPathComponent
        if let jsonData = try? JSONSerialization.data(withJSONObject: [name, content]),
           let jsArr = String(data: jsonData, encoding: .utf8) {
            webView?.evaluateJavaScript("window.__rattleOpenFile && window.__rattleOpenFile(...\(jsArr));")
        }
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        guard let first = urls.first else { return }
        if isPageLoaded {
            openFileInWebView(first)
        } else {
            pendingFileURL = first
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
    }

    @objc private func openDocumentAction(_ sender: Any?) {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.title = "Open RattleDoc Document"
        if panel.runModal() == .OK, let url = panel.url {
            openFileInWebView(url)
        }
    }

    @objc private func saveDocumentAction(_ sender: Any?) {
        webView?.evaluateJavaScript("window.__rattleMenuAction && window.__rattleMenuAction('save');")
    }

    @objc private func exportPdfAction(_ sender: Any?) {
        webView?.evaluateJavaScript("window.__rattleMenuAction && window.__rattleMenuAction('export-pdf');")
    }

    @objc private func exportZipAction(_ sender: Any?) {
        webView?.evaluateJavaScript("window.__rattleMenuAction && window.__rattleMenuAction('export-zip');")
    }

    private func setupMenus() {
        let mainMenu = NSMenu()

        let appItem = NSMenuItem()
        mainMenu.addItem(appItem)
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "About RattleDoc", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Hide RattleDoc", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        appMenu.addItem(withTitle: "Quit RattleDoc", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = appMenu

        let fileItem = NSMenuItem()
        mainMenu.addItem(fileItem)
        let fileMenu = NSMenu(title: "File")

        let openItem = NSMenuItem(title: "Open .rdoc…", action: #selector(openDocumentAction(_:)), keyEquivalent: "o")
        openItem.target = self
        fileMenu.addItem(openItem)

        let saveItem = NSMenuItem(title: "Save", action: #selector(saveDocumentAction(_:)), keyEquivalent: "s")
        saveItem.target = self
        fileMenu.addItem(saveItem)

        fileMenu.addItem(.separator())

        let exportPdfItem = NSMenuItem(title: "Export Vector PDF…", action: #selector(exportPdfAction(_:)), keyEquivalent: "e")
        exportPdfItem.target = self
        fileMenu.addItem(exportPdfItem)

        let exportZipItem = NSMenuItem(title: "Export PDF + Slides (.zip)…", action: #selector(exportZipAction(_:)), keyEquivalent: "e")
        exportZipItem.keyEquivalentModifierMask = [.command, .shift]
        exportZipItem.target = self
        fileMenu.addItem(exportZipItem)

        fileItem.submenu = fileMenu

        let editItem = NSMenuItem()
        mainMenu.addItem(editItem)
        let editMenu = NSMenu(title: "Edit")
        editMenu.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        editMenu.addItem(withTitle: "Redo", action: Selector(("redo:")), keyEquivalent: "Z")
        editMenu.addItem(.separator())
        editMenu.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        editMenu.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        editMenu.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        editMenu.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editItem.submenu = editMenu

        let winItem = NSMenuItem()
        mainMenu.addItem(winItem)
        let winMenu = NSMenu(title: "Window")
        winMenu.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        winMenu.addItem(withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        winItem.submenu = winMenu

        NSApplication.shared.mainMenu = mainMenu
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
