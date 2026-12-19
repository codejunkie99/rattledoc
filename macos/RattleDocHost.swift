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

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var window: NSWindow!
    var webView: WKWebView!
    var pendingFileURL: URL?

    private func nativeBinURL() -> URL {
        let exeDir = Bundle.main.executableURL!.deletingLastPathComponent()
        return exeDir.appendingPathComponent("rattledoc-bin")
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        setupMenus()

        let binURL = nativeBinURL()
        let schemeHandler = RattleDocSchemeHandler(binURL: binURL)
        let bridge = RattleDocBridge(binURL: binURL, schemeHandler: schemeHandler)

        let config = WKWebViewConfiguration()
        config.setURLSchemeHandler(schemeHandler, forURLScheme: "rattledoc")
        config.userContentController.addScriptMessageHandler(bridge, contentWorld: .page, name: "rattledoc")

        // Mark body as native macOS desktop window before first paint (enables real desktop vibrancy & traffic-light padding)
        let bootScript = WKUserScript(
            source: "window.__RATTLEDOC_NATIVE_MACOS__ = true;",
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        )
        config.userContentController.addUserScript(bootScript)

        let rect = NSRect(x: 0, y: 0, width: 1400, height: 880)
        window = NSWindow(
            contentRect: rect,
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = "RattleDoc"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isOpaque = false
        window.backgroundColor = .clear
        window.minSize = NSSize(width: 940, height: 620)
        window.center()
        window.delegate = self

        // Real macOS Liquid Glass desktop vibrancy behind translucent WKWebView
        let vibrancy = NSVisualEffectView(frame: rect)
        vibrancy.autoresizingMask = [.width, .height]
        vibrancy.material = .underWindowBackground
        vibrancy.blendingMode = .behindWindow
        vibrancy.state = .active

        webView = WKWebView(frame: rect, configuration: config)
        webView.autoresizingMask = [.width, .height]
        webView.setValue(false, forKey: "drawsBackground")

        vibrancy.addSubview(webView)
        window.contentView = vibrancy

        if let url = URL(string: "rattledoc://app/index.html") {
            webView.load(URLRequest(url: url))
        }

        window.makeKeyAndOrderFront(nil)
        NSApplication.shared.activate(ignoringOtherApps: true)
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        guard let first = urls.first,
              let content = try? String(contentsOf: first, encoding: .utf8) else { return }
        let name = first.deletingPathExtension().lastPathComponent
        if let jsonName = try? JSONSerialization.data(withJSONObject: [name, content]),
           let jsArr = String(data: jsonName, encoding: .utf8) {
            webView?.evaluateJavaScript("window.__rattleOpenFile && window.__rattleOpenFile(...\(jsArr));")
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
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
