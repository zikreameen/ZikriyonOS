# ZikriyonOS 2.1.0 — production polish (HTTPS, cursor editing, ziktest)

## Naya

- **HTTPS**: `wget https://...` — TLS 1.3 client (X25519 key share, ChaCha20-Poly1305,
  SHA-256/HKDF, server Finished verify). No_std Rust, no libc.
  (Certificate chain verify abhi nahi — note: server Finished transcript verify hota hai.)
- **Cursor editing**: Left/Right arrows se line me ghumo, beech me insert/backspace/delete
  (Home/End, Ctrl+A/E, Ctrl+K, Ctrl+W). Purani line delete karne ki zaroorat nahi.
- **`ziktest`** — ek command me 31 checks (files, pipes, control flow, users, man, log,
  stat, chmod, free, df ...), PASS/FAIL + summary. Exit status 1 agar koi fail.
- **mkfs /dev/sda/** — trailing slash ab chalega.
- **Network hints**: DNS fail hone par "no IPv4 — run: dhcp eth0" batata hai.
- **Fixes**: pipe + `>` redirect ek saath (`cat f | grep x > out`), `for/if ... done > file`
  redirect.

## Verify (v2.1.0 ISO)

- BIOS smoke: 35/35
- UEFI smoke: all passed
- ziktest: 31 passed, 0 failed
- https test (local TLS server 10.0.2.2:8443): handshake ok, 200 OK, 41 bytes saved
- cursor editing: "echo helo" -> left left -> "l" -> "echo hello" -> hello
