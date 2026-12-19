# syntax=docker/dockerfile:1
# Zero-libc, 1.7 MB standalone image containing ONLY the compiled Rattle ELF binary.
# Works natively on x86-64 Linux and on Apple Silicon / Intel Macs via:
#   docker build --platform linux/amd64 -t rattledoc:latest .
FROM scratch
COPY bin/rattle-doc /rattle-doc
ENTRYPOINT ["/rattle-doc"]
