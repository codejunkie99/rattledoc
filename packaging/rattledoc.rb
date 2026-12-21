class Rattledoc < Formula
  desc "Universal zero-Chrome document engine: Markdown, HTML/CSS, LaTeX Math, Syntax Code, Bookmarks/TOC, HarfBuzz, PDF/A-3b, PAdES, AES-128 & PPTX"
  homepage "https://github.com/codejunkie99/rattledoc"
  url "https://github.com/codejunkie99/rattledoc/archive/refs/tags/v2.5.0.tar.gz"
  license "Apache-2.0"
  head "https://github.com/codejunkie99/rattledoc.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "build", "--release", "--manifest-path", "rust-engine/Cargo.toml"
    bin.install "rust-engine/target/release/rattledoc"
  end

  test do
    assert_match "rattledoc 2.5.0", shell_output("#{bin}/rattledoc --version")
  end
end
