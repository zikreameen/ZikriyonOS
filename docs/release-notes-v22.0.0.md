# ZikriyonOS 22.0.0 — Windows 11 feel batch 13: Zinkyte HTML view

## Naya

- **Zinkyte HTML view**: `zinkyte <query>` / `zinkyte https://...` ab page ko
  `/tmp/zk.out` me download karke **tags strip karke** saaf text dikhata hai
  (up to 60 lines, 120 chars/line): `<tag>` hataye, `&amp; &lt; &gt; &quot; &nbsp;`
  decode, non-ASCII skip.
- Zinkyte GUI panel (F7) bhi isi text ko dikhata hai (run_capture ke through).

## Verify (QEMU)

- BIOS smoke 35/35, GUI smoke all passed
