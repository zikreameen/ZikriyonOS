# ZikriyonOS 8.0.0 — Zinkyte browser

Zinkyte = ZikriyonOS ka browser (naam sirf "Zinkyte" — "Zinkyte Browser" nahi).
Zinkyte search engine abhi live nahi hai (server band) — isliye default engine
Zinkyte hai par search ke liye google / bing / duckduckgo use karo.

## Naya (shell builtin)

```
zinkyte                     help + engine list (current engine par *)
zinkyte <query>             current engine se search (wget se fetch, TLS 1.3 https)
zinkyte https://host/path   page open
zinkyte engine              current engine dikhao
zinkyte engine google       engine switch (zinkyte | google | bing | duckduckgo | brevo)
```

- engines: **zinkyte** (default), google, bing, duckduckgo, brevo
- choice `/etc/zinkte.conf` me save hoti hai (`engine <name>`)
- query URL-encode hoti hai (space -> +, others %XX)
- Zinkyte engine se search karne pe note: "Zinkyte search server abhi live nahi hai"

## Verify (QEMU, serial)

```
zinkyte -> engines: zinkyte * google bing duckduckgo brevo + note
zinkyte engine bing -> engine: bing
```

## Design source

Zinkyte search engine implementation doc (ZikriyonDB v2.6.0 client, /v1/search API,
Stage 2 browser: low RAM, ad/tracker blocker, reader mode, encrypted history).
