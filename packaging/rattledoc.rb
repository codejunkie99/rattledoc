class Rattledoc < Formula
  desc "Zero-Chrome HarfBuzz PDF, PDF/A-3b Factur-X/ZUGFeRD, AES-128, PAdES Signing, HTML/CSS, SVG & MCP engine"
  homepage "https://github.com/codejunkie99/rattledoc"
  url "https://github.com/codejunkie99/rattledoc/archive/refs/tags/v2.4.0.tar.gz"
  license "Apache-2.0"
  head "https://github.com/codejunkie99/rattledoc.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "build", "--release", "--manifest-path", "rust-engine/Cargo.toml"
    bin.install "rust-engine/target/release/rattledoc"
  end

  test do
    assert_match "rattledoc 2.4.0", shell_output("#{bin}/rattledoc --version")
  end
end
