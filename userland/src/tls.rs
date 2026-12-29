//! Minimal TLS 1.3 client for zik-sh `wget https://...`
//!
//! Crypto: SHA-256, HMAC-SHA256, HKDF (TLS 1.3 labels), ChaCha20-Poly1305, X25519.
//! Cipher suite: TLS_CHACHA20_POLY1305_SHA256 (0x1303), key share x25519.
//!
//! NOTE: the server certificate is NOT verified (no X.509 chain check yet) — the
//! handshake still authenticates the transcript via the server Finished MAC.

#![allow(dead_code)]

// ---------- SHA-256 ----------

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    n: usize,
    total: u64,
}

impl Sha256 {
    pub fn new() -> Self {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            n: 0,
            total: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K256[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        while !data.is_empty() {
            let take = if 64 - self.n < data.len() { 64 - self.n } else { data.len() };
            self.buf[self.n..self.n + take].copy_from_slice(&data[..take]);
            self.n += take;
            data = &data[take..];
            if self.n == 64 {
                let block = self.buf;
                Sha256::compress(&mut self.h, &block);
                self.n = 0;
            }
        }
    }

    pub fn finish(&mut self) -> [u8; 32] {
        let bits = self.total * 8;
        self.buf[self.n] = 0x80;
        self.n += 1;
        if self.n > 56 {
            for i in self.n..64 {
                self.buf[i] = 0;
            }
            let block = self.buf;
            Sha256::compress(&mut self.h, &block);
            self.n = 0;
        }
        for i in self.n..56 {
            self.buf[i] = 0;
        }
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        let block = self.buf;
        Sha256::compress(&mut self.h, &block);
        let mut out = [0u8; 32];
        for i in 0..8 {
            out[i * 4..i * 4 + 4].copy_from_slice(&self.h[i].to_be_bytes());
        }
        out
    }
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut s = Sha256::new();
    s.update(data);
    s.finish()
}

pub fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let h = sha256(key);
        k[..32].copy_from_slice(&h);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut s = Sha256::new();
    s.update(&ipad);
    s.update(data);
    let ih = s.finish();
    let mut s2 = Sha256::new();
    s2.update(&opad);
    s2.update(&ih);
    s2.finish()
}

fn hkdf_extract(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    hmac(salt, ikm)
}

/// HKDF-Expand-Label from TLS 1.3 (RFC 8446 §7.1)
fn hkdf_expand_label(secret: &[u8; 32], label: &str, ctx: &[u8], out: &mut [u8]) {
    let mut info = [0u8; 300];
    let mut n = 0usize;
    info[0] = (out.len() >> 8) as u8;
    info[1] = out.len() as u8;
    n = 2;
    let lb = label.as_bytes();
    info[n] = (6 + lb.len()) as u8;
    n += 1;
    for &c in b"tls13 " {
        info[n] = c;
        n += 1;
    }
    for &c in lb {
        info[n] = c;
        n += 1;
    }
    info[n] = ctx.len() as u8;
    n += 1;
    for &c in ctx {
        info[n] = c;
        n += 1;
    }
    let mut prev = [0u8; 32];
    let mut done = 0usize;
    let mut counter = 1u8;
    while done < out.len() {
        let mut tmp = [0u8; 320];
        let mut tl = 0usize;
        if counter > 1 {
            tmp[..32].copy_from_slice(&prev);
            tl = 32;
        }
        tmp[tl..tl + n].copy_from_slice(&info[..n]);
        tl += n;
        tmp[tl] = counter;
        tl += 1;
        let t = hmac(secret, &tmp[..tl]);
        let take = if out.len() - done < 32 { out.len() - done } else { 32 };
        out[done..done + take].copy_from_slice(&t[..take]);
        prev = t;
        done += take;
        counter += 1;
    }
}

// ---------- ChaCha20-Poly1305 (RFC 8439) ----------

fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let mut st = [0u32; 16];
    st[0] = 0x61707865;
    st[1] = 0x3320646e;
    st[2] = 0x79622d32;
    st[3] = 0x6b206574;
    for i in 0..8 {
        st[4 + i] = u32::from_le_bytes([key[i * 4], key[i * 4 + 1], key[i * 4 + 2], key[i * 4 + 3]]);
    }
    st[12] = counter;
    for i in 0..3 {
        st[13 + i] = u32::from_le_bytes([
            nonce[i * 4],
            nonce[i * 4 + 1],
            nonce[i * 4 + 2],
            nonce[i * 4 + 3],
        ]);
    }
    let mut x = st;
    for _ in 0..10 {
        qr(&mut x, 0, 4, 8, 12);
        qr(&mut x, 1, 5, 9, 13);
        qr(&mut x, 2, 6, 10, 14);
        qr(&mut x, 3, 7, 11, 15);
        qr(&mut x, 0, 5, 10, 15);
        qr(&mut x, 1, 6, 11, 12);
        qr(&mut x, 2, 7, 8, 13);
        qr(&mut x, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let v = x[i].wrapping_add(st[i]);
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn qr(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    x[a] = x[a].wrapping_add(x[b]);
    x[d] ^= x[a];
    x[d] = x[d].rotate_left(16);
    x[c] = x[c].wrapping_add(x[d]);
    x[b] ^= x[c];
    x[b] = x[b].rotate_left(12);
    x[a] = x[a].wrapping_add(x[b]);
    x[d] ^= x[a];
    x[d] = x[d].rotate_left(8);
    x[c] = x[c].wrapping_add(x[d]);
    x[b] ^= x[c];
    x[b] = x[b].rotate_left(7);
}

fn chacha20_xor(key: &[u8; 32], nonce: &[u8; 12], counter: u32, data: &mut [u8]) {
    let mut ctr = counter;
    let mut off = 0usize;
    while off < data.len() {
        let block = chacha20_block(key, ctr, nonce);
        let n = if data.len() - off < 64 { data.len() - off } else { 64 };
        for i in 0..n {
            data[off + i] ^= block[i];
        }
        off += n;
        ctr = ctr.wrapping_add(1);
    }
}

struct Poly1305 {
    r: [u32; 5],
    h: [u32; 5],
    pad: [u32; 4],
    buf: [u8; 16],
    blen: usize,
}

impl Poly1305 {
    fn new(key: &[u8; 32]) -> Self {
        let t0 = u32::from_le_bytes([key[0], key[1], key[2], key[3]]);
        let t1 = u32::from_le_bytes([key[4], key[5], key[6], key[7]]);
        let t2 = u32::from_le_bytes([key[8], key[9], key[10], key[11]]);
        let t3 = u32::from_le_bytes([key[12], key[13], key[14], key[15]]);
        let r = [
            t0 & 0x3ffffff,
            ((t0 >> 26) | (t1 << 6)) & 0x3ffff03,
            ((t1 >> 20) | (t2 << 12)) & 0x3ffc0ff,
            ((t2 >> 14) | (t3 << 18)) & 0x3f03fff,
            (t3 >> 8) & 0x00fffff,
        ];
        let pad = [
            u32::from_le_bytes([key[16], key[17], key[18], key[19]]),
            u32::from_le_bytes([key[20], key[21], key[22], key[23]]),
            u32::from_le_bytes([key[24], key[25], key[26], key[27]]),
            u32::from_le_bytes([key[28], key[29], key[30], key[31]]),
        ];
        Poly1305 { r, h: [0; 5], pad, buf: [0; 16], blen: 0 }
    }

    fn block(&mut self, m: &[u8; 16], hibit: u32) {
        let h = &mut self.h;
        let r = &self.r;
        let t0 = u32::from_le_bytes([m[0], m[1], m[2], m[3]]);
        let t1 = u32::from_le_bytes([m[4], m[5], m[6], m[7]]);
        let t2 = u32::from_le_bytes([m[8], m[9], m[10], m[11]]);
        let t3 = u32::from_le_bytes([m[12], m[13], m[14], m[15]]);
        h[0] += t0 & 0x3ffffff;
        h[1] += ((t0 >> 26) | (t1 << 6)) & 0x3ffffff;
        h[2] += ((t1 >> 20) | (t2 << 12)) & 0x3ffffff;
        h[3] += ((t2 >> 14) | (t3 << 18)) & 0x3ffffff;
        h[4] += (t3 >> 8) | hibit;

        let s1 = r[1] * 5;
        let s2 = r[2] * 5;
        let s3 = r[3] * 5;
        let s4 = r[4] * 5;
        let d0 = (h[0] as u64 * r[0] as u64) + (h[1] as u64 * s4 as u64) + (h[2] as u64 * s3 as u64) + (h[3] as u64 * s2 as u64) + (h[4] as u64 * s1 as u64);
        let d1 = (h[0] as u64 * r[1] as u64) + (h[1] as u64 * r[0] as u64) + (h[2] as u64 * s4 as u64) + (h[3] as u64 * s3 as u64) + (h[4] as u64 * s2 as u64);
        let d2 = (h[0] as u64 * r[2] as u64) + (h[1] as u64 * r[1] as u64) + (h[2] as u64 * r[0] as u64) + (h[3] as u64 * s4 as u64) + (h[4] as u64 * s3 as u64);
        let d3 = (h[0] as u64 * r[3] as u64) + (h[1] as u64 * r[2] as u64) + (h[2] as u64 * r[1] as u64) + (h[3] as u64 * r[0] as u64) + (h[4] as u64 * s4 as u64);
        let d4 = (h[0] as u64 * r[4] as u64) + (h[1] as u64 * r[3] as u64) + (h[2] as u64 * r[2] as u64) + (h[3] as u64 * r[1] as u64) + (h[4] as u64 * r[0] as u64);

        let mut c = (d0 >> 26) as u32;
        h[0] = (d0 as u32) & 0x3ffffff;
        let d1 = d1 + c as u64;
        c = (d1 >> 26) as u32;
        h[1] = (d1 as u32) & 0x3ffffff;
        let d2 = d2 + c as u64;
        c = (d2 >> 26) as u32;
        h[2] = (d2 as u32) & 0x3ffffff;
        let d3 = d3 + c as u64;
        c = (d3 >> 26) as u32;
        h[3] = (d3 as u32) & 0x3ffffff;
        let d4 = d4 + c as u64;
        c = (d4 >> 26) as u32;
        h[4] = (d4 as u32) & 0x3ffffff;
        h[0] += c * 5;
        let c2 = h[0] >> 26;
        h[0] &= 0x3ffffff;
        h[1] += c2;
    }

    fn update(&mut self, mut data: &[u8]) {
        if self.blen > 0 {
            let take = if 16 - self.blen < data.len() { 16 - self.blen } else { data.len() };
            self.buf[self.blen..self.blen + take].copy_from_slice(&data[..take]);
            self.blen += take;
            data = &data[take..];
            if self.blen == 16 {
                let b = self.buf;
                self.block(&b, 1 << 24);
                self.blen = 0;
            }
        }
        while data.len() >= 16 {
            let mut b = [0u8; 16];
            b.copy_from_slice(&data[..16]);
            self.block(&b, 1 << 24);
            data = &data[16..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.blen = data.len();
        }
    }

    fn finish(mut self) -> [u8; 16] {
        if self.blen > 0 {
            let mut b = [0u8; 16];
            b[..self.blen].copy_from_slice(&self.buf[..self.blen]);
            b[self.blen] = 1;
            self.block(&b, 0);
        }
        let h = &mut self.h;
        let mut c = h[1] >> 26;
        h[1] &= 0x3ffffff;
        h[2] += c;
        c = h[2] >> 26;
        h[2] &= 0x3ffffff;
        h[3] += c;
        c = h[3] >> 26;
        h[3] &= 0x3ffffff;
        h[4] += c;
        c = h[4] >> 26;
        h[4] &= 0x3ffffff;
        h[0] += c * 5;
        c = h[0] >> 26;
        h[0] &= 0x3ffffff;
        h[1] += c;

        let mut g = [0u32; 5];
        let mut c2 = h[1] >> 26;
        h[1] &= 0x3ffffff;
        h[2] += c2;
        c2 = h[2] >> 26;
        h[2] &= 0x3ffffff;
        h[3] += c2;
        c2 = h[3] >> 26;
        h[3] &= 0x3ffffff;
        h[4] += c2;
        c2 = h[4] >> 26;
        h[4] &= 0x3ffffff;
        h[0] += c2 * 5;
        c2 = h[0] >> 26;
        h[0] &= 0x3ffffff;
        h[1] += c2;

        g[0] = h[0].wrapping_add(5);
        c2 = g[0] >> 26;
        g[0] &= 0x3ffffff;
        g[1] = h[1].wrapping_add(c2);
        c2 = g[1] >> 26;
        g[1] &= 0x3ffffff;
        g[2] = h[2].wrapping_add(c2);
        c2 = g[2] >> 26;
        g[2] &= 0x3ffffff;
        g[3] = h[3].wrapping_add(c2);
        c2 = g[3] >> 26;
        g[3] &= 0x3ffffff;
        g[4] = h[4].wrapping_add(c2).wrapping_sub(1 << 26);

        let mask = (g[4] >> 31).wrapping_sub(1);
        for i in 0..5 {
            g[i] &= mask;
            h[i] &= !mask;
            h[i] |= g[i];
        }

        let f0 = ((h[0]) | (h[1] << 26)) as u64 + self.pad[0] as u64;
        let f1 = ((h[1] >> 6) | (h[2] << 20)) as u64 + self.pad[1] as u64 + (f0 >> 32);
        let f2 = ((h[2] >> 12) | (h[3] << 14)) as u64 + self.pad[2] as u64 + (f1 >> 32);
        let f3 = ((h[3] >> 18) | (h[4] << 8)) as u64 + self.pad[3] as u64 + (f2 >> 32);
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&(f0 as u32).to_le_bytes());
        out[4..8].copy_from_slice(&(f1 as u32).to_le_bytes());
        out[8..12].copy_from_slice(&(f2 as u32).to_le_bytes());
        out[12..16].copy_from_slice(&(f3 as u32).to_le_bytes());
        out
    }
}

/// AEAD ChaCha20-Poly1305 seal: OUT = ciphertext || 16-byte tag (len = pt.len() + 16).
pub fn aead_seal(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], pt: &[u8], out: &mut [u8]) -> usize {
    let block0 = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&block0[..32]);
    let n = pt.len();
    out[..n].copy_from_slice(pt);
    chacha20_xor(key, nonce, 1, &mut out[..n]);
    let mut p = Poly1305::new(&otk);
    p.update(aad);
    let mut pad = [0u8; 16];
    let padlen = (16 - (aad.len() % 16)) % 16;
    p.update(&pad[..padlen]);
    p.update(&out[..n]);
    let padlen2 = (16 - (n % 16)) % 16;
    p.update(&pad[..padlen2]);
    let mut lens = [0u8; 16];
    lens[..8].copy_from_slice(&(aad.len() as u64).to_le_bytes());
    lens[8..].copy_from_slice(&(n as u64).to_le_bytes());
    p.update(&lens);
    let tag = p.finish();
    out[n..n + 16].copy_from_slice(&tag);
    n + 16
}

/// AEAD open: CT = ciphertext || tag. Returns true and writes plaintext to OUT.
pub fn aead_open(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], ct: &[u8], out: &mut [u8]) -> bool {
    if ct.len() < 16 {
        return false;
    }
    let n = ct.len() - 16;
    let block0 = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&block0[..32]);
    let mut p = Poly1305::new(&otk);
    p.update(aad);
    let mut pad = [0u8; 16];
    let padlen = (16 - (aad.len() % 16)) % 16;
    p.update(&pad[..padlen]);
    p.update(&ct[..n]);
    let padlen2 = (16 - (n % 16)) % 16;
    p.update(&pad[..padlen2]);
    let mut lens = [0u8; 16];
    lens[..8].copy_from_slice(&(aad.len() as u64).to_le_bytes());
    lens[8..].copy_from_slice(&(n as u64).to_le_bytes());
    p.update(&lens);
    let tag = p.finish();
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= tag[i] ^ ct[n + i];
    }
    if diff != 0 {
        return false;
    }
    out[..n].copy_from_slice(&ct[..n]);
    chacha20_xor(key, nonce, 1, &mut out[..n]);
    true
}

// ---------- X25519 (port of TweetNaCl crypto_scalarmult) ----------

type Gf = [i64; 16];

fn car25519(o: &mut Gf) {
    for i in 0..16 {
        o[i] += 1 << 16;
        let c = o[i] >> 16;
        let idx = if i < 15 { i + 1 } else { 0 };
        o[idx] += c - 1 + 37 * (c - 1) * (if i == 15 { 1 } else { 0 });
        o[i] -= c << 16;
    }
}

fn sel25519(p: &mut Gf, q: &mut Gf, b: i64) {
    let c = !(b - 1);
    for i in 0..16 {
        let t = c & (p[i] ^ q[i]);
        p[i] ^= t;
        q[i] ^= t;
    }
}

fn pack25519(o: &mut [u8; 32], n: &Gf) {
    let mut t: Gf = *n;
    car25519(&mut t);
    car25519(&mut t);
    car25519(&mut t);
    for _ in 0..2 {
        let mut m: Gf = [0; 16];
        m[0] = t[0] - 0xffed;
        for i in 1..15 {
            m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1);
            m[i - 1] &= 0xffff;
        }
        m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
        let b = (m[15] >> 16) & 1;
        m[14] &= 0xffff;
        sel25519(&mut t, &mut m, 1 - b);
    }
    for i in 0..16 {
        o[2 * i] = (t[i] & 0xff) as u8;
        o[2 * i + 1] = ((t[i] >> 8) & 0xff) as u8;
    }
}

fn unpack25519(o: &mut Gf, n: &[u8; 32]) {
    for i in 0..16 {
        o[i] = n[2 * i] as i64 + ((n[2 * i + 1] as i64) << 8);
    }
    o[15] &= 0x7fff;
}

fn gf_add(a: &Gf, b: &Gf) -> Gf {
    let mut o: Gf = [0; 16];
    for i in 0..16 {
        o[i] = a[i] + b[i];
    }
    o
}

fn gf_sub(a: &Gf, b: &Gf) -> Gf {
    let mut o: Gf = [0; 16];
    for i in 0..16 {
        o[i] = a[i] - b[i];
    }
    o
}

fn gf_mul(a: &Gf, b: &Gf) -> Gf {
    let mut t = [0i64; 31];
    for i in 0..16 {
        for j in 0..16 {
            t[i + j] += a[i] * b[j];
        }
    }
    for i in 0..15 {
        t[i] += 38 * t[i + 16];
    }
    let mut o: Gf = [0; 16];
    for i in 0..16 {
        o[i] = t[i];
    }
    car25519(&mut o);
    car25519(&mut o);
    o
}

fn gf_sq(a: &Gf) -> Gf {
    gf_mul(a, a)
}

fn inv25519(i: &Gf) -> Gf {
    let mut c: Gf = *i;
    let mut a = 253i32;
    while a >= 0 {
        c = gf_sq(&c);
        if a != 2 && a != 4 {
            c = gf_mul(&c, i);
        }
        a -= 1;
    }
    c
}

pub fn x25519(scalar: &[u8; 32], point: &[u8; 32]) -> [u8; 32] {
    let mut z = *scalar;
    z[31] = (z[31] & 127) | 64;
    z[0] &= 248;
    let mut x = [0i64; 80];
    let mut xp: Gf = [0; 16];
    unpack25519(&mut xp, point);
    let mut a: Gf = [0; 16];
    let mut b: Gf = [0; 16];
    let mut c: Gf = [0; 16];
    let mut d: Gf = [0; 16];
    let mut e: Gf = [0; 16];
    let mut f: Gf = [0; 16];
    for i in 0..16 {
        b[i] = xp[i];
    }
    a[0] = 1;
    d[0] = 1;
    let mut i = 254i32;
    while i >= 0 {
        let r = ((z[(i >> 3) as usize] >> (i & 7)) & 1) as i64;
        sel25519(&mut a, &mut b, r);
        sel25519(&mut c, &mut d, r);
        e = gf_add(&a, &c);
        a = gf_sub(&a, &c);
        c = gf_add(&b, &d);
        b = gf_sub(&b, &d);
        d = gf_sq(&e);
        f = gf_sq(&a);
        a = gf_mul(&c, &a);
        c = gf_mul(&b, &e);
        e = gf_add(&a, &c);
        a = gf_sub(&a, &c);
        b = gf_sq(&a);
        c = gf_sub(&d, &f);
        let mut k = [0i64; 16];
        k[0] = 121665;
        a = gf_mul(&c, &k);
        a = gf_add(&a, &d);
        c = gf_mul(&c, &a);
        a = gf_mul(&d, &f);
        d = gf_mul(&b, &xp);
        b = gf_sq(&e);
        sel25519(&mut a, &mut b, r);
        sel25519(&mut c, &mut d, r);
        i -= 1;
    }
    for i in 0..16 {
        x[i + 16] = a[i];
        x[i + 32] = c[i];
        x[i + 48] = b[i];
        x[i + 64] = d[i];
    }
    let mut t1: Gf = [0; 16];
    for i in 0..16 {
        t1[i] = x[i + 32];
    }
    let t2 = inv25519(&t1);
    let mut t3: Gf = [0; 16];
    for i in 0..16 {
        t3[i] = x[i + 16];
    }
    let t4 = gf_mul(&t3, &t2);
    let mut out = [0u8; 32];
    pack25519(&mut out, &t4);
    out
}

pub fn x25519_base(scalar: &[u8; 32]) -> [u8; 32] {
    let mut base = [0u8; 32];
    base[0] = 9;
    x25519(scalar, &base)
}

// ---------- TLS 1.3 client ----------

pub static mut TLS_DEBUG: bool = false;

fn tdbg(msg: &str) {
    unsafe {
        if TLS_DEBUG {
            crate::sys::write(2, msg.as_ptr(), msg.len());
        }
    }
}

pub static mut TLS_CKEY: [u8; 32] = [0; 32];
pub static mut TLS_CIV: [u8; 12] = [0; 12];
pub static mut TLS_CSEQ: u64 = 0;
pub static mut TLS_SKEY: [u8; 32] = [0; 32];
pub static mut TLS_SIV: [u8; 12] = [0; 12];
pub static mut TLS_SSEQ: u64 = 0;
static mut TLS_RBUF: [u8; 17408] = [0; 17408];
static mut TLS_RPOS: usize = 0;
static mut TLS_RLEN: usize = 0;

fn prng_fill(out: &mut [u8]) {
    // xorshift64* seeded from the monotonic clock (good enough for handshake randoms)
    let mut s = unsafe { crate::sys::mono_ms() } ^ 0x9E3779B97F4A7C15;
    s ^= s >> 12;
    s ^= s << 25;
    s ^= s >> 27;
    for b in out.iter_mut() {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        *b = (s.wrapping_mul(0x2545F4914F6CDD1D) >> 56) as u8;
    }
}

unsafe fn recv_exact(fd: isize, buf: &mut [u8], n: usize) -> bool {
    let mut got = 0usize;
    while got < n {
        let r = crate::sys::read(fd, buf.as_mut_ptr().add(got), n - got);
        if r <= 0 {
            return false;
        }
        got += r as usize;
    }
    true
}

unsafe fn send_all(fd: isize, buf: &[u8]) -> bool {
    let mut off = 0usize;
    while off < buf.len() {
        let w = crate::sys::write(fd, buf.as_ptr().add(off), buf.len() - off);
        if w <= 0 {
            return false;
        }
        off += w as usize;
    }
    true
}

unsafe fn send_record_plain(fd: isize, rtype: u8, payload: &[u8]) -> bool {
    let mut hdr = [0u8; 5];
    hdr[0] = rtype;
    hdr[1] = 0x03;
    hdr[2] = 0x01;
    hdr[3] = (payload.len() >> 8) as u8;
    hdr[4] = payload.len() as u8;
    if !send_all(fd, &hdr) {
        return false;
    }
    send_all(fd, payload)
}

/// Send an encrypted record (type 0x17) with the current client key/seq.
unsafe fn send_record_enc(fd: isize, ctype: u8, data: &[u8]) -> bool {
    let key = TLS_CKEY;
    let mut iv = TLS_CIV;
    let seq = TLS_CSEQ;
    TLS_CSEQ += 1;
    let sb = seq.to_be_bytes();
    for i in 0..8 {
        iv[4 + i] ^= sb[i];
    }
    let mut inner = [0u8; 512];
    let n = data.len();
    if n + 1 > inner.len() {
        return false;
    }
    inner[..n].copy_from_slice(data);
    inner[n] = ctype;
    let inner_len = n + 1;
    let mut hdr = [0u8; 5];
    hdr[0] = 0x17;
    hdr[1] = 0x03;
    hdr[2] = 0x03;
    hdr[3] = ((inner_len + 16) >> 8) as u8;
    hdr[4] = (inner_len + 16) as u8;
    let mut out = [0u8; 560];
    let ct = aead_seal(&key, &iv, &hdr, &inner[..inner_len], &mut out);
    if !send_all(fd, &hdr) {
        return false;
    }
    send_all(fd, &out[..ct])
}

/// Read one encrypted record from the server, decrypt it with the server key.
/// Returns (content type, plaintext length) and writes plaintext into OUT.
unsafe fn recv_record_enc(fd: isize, out: &mut [u8]) -> Option<(u8, usize)> {
    loop {
        let mut hdr = [0u8; 5];
        if !recv_exact(fd, &mut hdr, 5) {
            tdbg("tdbg: recv header failed\n");
            return None;
        }
        let rtype = hdr[0];
        let rlen = ((hdr[3] as usize) << 8) | hdr[4] as usize;
        if rlen > 17408 {
            tdbg("tdbg: record too large\n");
            return None;
        }
        if rtype != 0x17 {
            // ChangeCipherSpec (0x14) or other plaintext records: read and skip
            let mut tmp = [0u8; 17408];
            if rlen > 0 && !recv_exact(fd, &mut tmp, rlen) {
                return None;
            }
            if rtype == 0x15 {
                tdbg("tdbg: server alert\n");
                return None;
            }
            tdbg("tdbg: skipped non-app record\n");
            continue;
        }
        if rlen < 16 {
            return None;
        }
        let mut ct = [0u8; 17408];
        if !recv_exact(fd, &mut ct, rlen) {
            return None;
        }
        let key = TLS_SKEY;
        let mut iv = TLS_SIV;
        let seq = TLS_SSEQ;
        TLS_SSEQ += 1;
        let sb = seq.to_be_bytes();
        for i in 0..8 {
            iv[4 + i] ^= sb[i];
        }
        if !aead_open(&key, &iv, &hdr, &ct[..rlen], out) {
            tdbg("tdbg: aead_open failed\n");
            return None;
        }
        let mut n = rlen - 16;
        while n > 0 && out[n - 1] == 0 {
            n -= 1;
        }
        if n == 0 {
            return None;
        }
        let ctype = out[n - 1];
        return Some((ctype, n - 1));
    }
}

/// Perform a TLS 1.3 handshake on a connected TCP socket for HOST.
pub fn tls_connect(fd: isize, host: &str) -> bool {
    unsafe {
        // --- ClientHello ---
        let mut ch = [0u8; 512];
        let mut p = 4usize;
        ch[0] = 1; // handshake type: client_hello
        ch[p] = 0x03;
        ch[p + 1] = 0x03;
        p += 2;
        let mut rnd = [0u8; 32];
        prng_fill(&mut rnd);
        ch[p..p + 32].copy_from_slice(&rnd);
        p += 32;
        let mut sid = [0u8; 32];
        prng_fill(&mut sid);
        ch[p] = 32;
        p += 1;
        ch[p..p + 32].copy_from_slice(&sid);
        p += 32;
        // cipher suites: TLS_CHACHA20_POLY1305_SHA256
        ch[p] = 0;
        ch[p + 1] = 2;
        ch[p + 2] = 0x13;
        ch[p + 3] = 0x03;
        p += 4;
        ch[p] = 1;
        ch[p + 1] = 0;
        p += 2;
        // extensions
        let ext_len_pos = p;
        p += 2;
        // server_name (0x0000)
        let hn = host.len();
        ch[p] = 0x00;
        ch[p + 1] = 0x00;
        let sn_len = hn + 5;
        ch[p + 2] = (sn_len >> 8) as u8;
        ch[p + 3] = sn_len as u8;
        ch[p + 4] = ((hn + 3) >> 8) as u8;
        ch[p + 5] = (hn + 3) as u8;
        ch[p + 6] = 0;
        ch[p + 7] = (hn >> 8) as u8;
        ch[p + 8] = hn as u8;
        for i in 0..hn {
            ch[p + 9 + i] = host.as_bytes()[i];
        }
        p += 9 + hn;
        // supported_versions (0x002b): TLS 1.3
        ch[p] = 0x00;
        ch[p + 1] = 0x2b;
        ch[p + 2] = 0x00;
        ch[p + 3] = 3;
        ch[p + 4] = 2;
        ch[p + 5] = 0x03;
        ch[p + 6] = 0x04;
        p += 7;
        // supported_groups (0x000a): x25519
        ch[p] = 0x00;
        ch[p + 1] = 0x0a;
        ch[p + 2] = 0x00;
        ch[p + 3] = 4;
        ch[p + 4] = 0x00;
        ch[p + 5] = 2;
        ch[p + 6] = 0x00;
        ch[p + 7] = 0x1d;
        p += 8;
        // signature_algorithms (0x000d)
        ch[p] = 0x00;
        ch[p + 1] = 0x0d;
        ch[p + 2] = 0x00;
        ch[p + 3] = 8;
        ch[p + 4] = 0x00;
        ch[p + 5] = 6;
        ch[p + 6] = 0x04;
        ch[p + 7] = 0x03; // ecdsa_secp256r1_sha256
        ch[p + 8] = 0x08;
        ch[p + 9] = 0x04; // rsa_pss_rsae_sha256
        ch[p + 10] = 0x04;
        ch[p + 11] = 0x01; // rsa_pkcs1_sha256
        p += 12;
        // key_share (0x0033): x25519
        let mut priv_k = [0u8; 32];
        prng_fill(&mut priv_k);
        let pub_k = x25519_base(&priv_k);
        ch[p] = 0x00;
        ch[p + 1] = 0x33;
        ch[p + 2] = 0x00;
        ch[p + 3] = 38;
        ch[p + 4] = 0x00;
        ch[p + 5] = 36;
        ch[p + 6] = 0x00;
        ch[p + 7] = 0x1d;
        ch[p + 8] = 0x00;
        ch[p + 9] = 32;
        ch[p + 10..p + 42].copy_from_slice(&pub_k);
        p += 42;
        let ext_len = p - ext_len_pos - 2;
        ch[ext_len_pos] = (ext_len >> 8) as u8;
        ch[ext_len_pos + 1] = ext_len as u8;
        let hs_len = p - 4;
        ch[1] = (hs_len >> 16) as u8;
        ch[2] = (hs_len >> 8) as u8;
        ch[3] = hs_len as u8;

        // transcript
        let mut tr = [0u8; 4096];
        let mut trl = 0usize;
        tr[..p].copy_from_slice(&ch[..p]);
        trl = p;

        tdbg("tdbg: sending ClientHello\n");
        if !send_record_plain(fd, 0x16, &ch[..p]) {
            return false;
        }

        // --- read ServerHello ---
        let mut server_pub = [0u8; 32];
        let mut got_sh = false;
        let mut tries = 0;
        while !got_sh && tries < 8 {
            tries += 1;
            let mut hdr = [0u8; 5];
            if !recv_exact(fd, &mut hdr, 5) {
                return false;
            }
            let rlen = ((hdr[3] as usize) << 8) | hdr[4] as usize;
            if rlen > 4096 || rlen < 4 {
                return false;
            }
            let mut rec = [0u8; 4096];
            if !recv_exact(fd, &mut rec, rlen) {
                return false;
            }
            if hdr[0] != 0x16 {
                continue;
            }
            // handshake message: type(1) len(3) body
            let mtype = rec[0];
            let mlen = ((rec[1] as usize) << 16) | ((rec[2] as usize) << 8) | rec[3] as usize;
            tdbg("tdbg: record type 0x16\n");
            if mtype != 2 || mlen + 4 > rlen {
                tdbg("tdbg: not a ServerHello\n");
                continue;
            }
            tdbg("tdbg: got ServerHello\n");
            // parse ServerHello
            let mut q = 4;
            q += 2; // legacy_version
            q += 32; // random
            let sid_len = rec[q] as usize;
            q += 1 + sid_len;
            let cs = ((rec[q] as u16) << 8) | rec[q + 1] as u16;
            tdbg("tdbg: server cipher suite\n");
            if cs != 0x1303 {
                tdbg("tdbg: cipher suite mismatch\n");
                return false;
            }
            q += 2;
            q += 1; // compression
            let ex_len = ((rec[q] as usize) << 8) | rec[q + 1] as usize;
            q += 2;
            let ex_end = q + ex_len;
            while q + 4 <= ex_end {
                let et = ((rec[q] as usize) << 8) | rec[q + 1] as usize;
                let el = ((rec[q + 2] as usize) << 8) | rec[q + 3] as usize;
                q += 4;
                if et == 0x0033 && el >= 36 {
                    // key_share: group(2) len(2) key(32)
                    let group = ((rec[q] as usize) << 8) | rec[q + 1] as usize;
                    if group != 0x001d {
                        return false;
                    }
                    server_pub.copy_from_slice(&rec[q + 4..q + 36]);
                }
                q += el;
            }
            tr[trl..trl + 4 + mlen].copy_from_slice(&rec[..4 + mlen]);
            trl += 4 + mlen;
            got_sh = true;
        }
        if !got_sh {
            return false;
        }

        tdbg("tdbg: ServerHello parsed, key schedule\n");
        // --- key schedule ---
        let shared = x25519(&priv_k, &server_pub);
        let th = sha256(&tr[..trl]);
        let zeros = [0u8; 32];
        let early = hkdf_extract(&zeros, &zeros);
        let mut derived = [0u8; 32];
        let empty = sha256(b"");
        hkdf_expand_label(&early, "derived", &empty, &mut derived);
        let hs_secret = hkdf_extract(&derived, &shared);
        let mut c_hs = [0u8; 32];
        let mut s_hs = [0u8; 32];
        hkdf_expand_label(&hs_secret, "c hs traffic", &th, &mut c_hs);
        hkdf_expand_label(&hs_secret, "s hs traffic", &th, &mut s_hs);
        let mut ck = [0u8; 32];
        let mut civ = [0u8; 12];
        let mut sk = [0u8; 32];
        let mut siv = [0u8; 12];
        hkdf_expand_label(&c_hs, "key", b"", &mut ck);
        hkdf_expand_label(&c_hs, "iv", b"", &mut civ);
        hkdf_expand_label(&s_hs, "key", b"", &mut sk);
        hkdf_expand_label(&s_hs, "iv", b"", &mut siv);
        TLS_CKEY = ck;
        TLS_CIV = civ;
        TLS_CSEQ = 0;
        TLS_SKEY = sk;
        TLS_SIV = siv;
        TLS_SSEQ = 0;

        tdbg("tdbg: handshake keys derived, reading encrypted handshake\n");
        // --- read server encrypted handshake (EncryptedExtensions, Certificate, CertVerify, Finished) ---
        let mut shs = [0u8; 4096];
        let mut shs_len = 0usize;
        let mut got_finished = false;
        let mut guard = 0;
        while !got_finished && guard < 16 {
            guard += 1;
            let mut pt = [0u8; 4096];
            let (ct, n) = match recv_record_enc(fd, &mut pt) {
                Some(v) => v,
                None => {
                    tdbg("tdbg: recv_record_enc failed\n");
                    return false;
                }
            };
            tdbg("tdbg: decrypted record\n");
            if ct != 0x16 {
                continue;
            }
            // may contain several handshake messages
            let mut off = 0usize;
            while off + 4 <= n {
                let mt = pt[off];
                let ml = ((pt[off + 1] as usize) << 16) | ((pt[off + 2] as usize) << 8) | pt[off + 3] as usize;
                if off + 4 + ml > n {
                    break;
                }
                if mt == 20 {
                    // Finished: verify_data = HMAC(finished_key, transcript_hash)
                    let mut fk = [0u8; 32];
                    hkdf_expand_label(&s_hs, "finished", b"", &mut fk);
                    let th2 = sha256(&tr[..trl]);
                    let expect = hmac(&fk, &th2);
                    let got = &pt[off + 4..off + 4 + 32];
                    tdbg("tdbg: server Finished check\n");
                    if got != &expect[..] {
                        tdbg("tdbg: server Finished MISMATCH\n");
                        return false;
                    }
                    tr[trl..trl + 4 + ml].copy_from_slice(&pt[off..off + 4 + ml]);
                    trl += 4 + ml;
                    got_finished = true;
                } else {
                    tr[trl..trl + 4 + ml].copy_from_slice(&pt[off..off + 4 + ml]);
                    trl += 4 + ml;
                }
                off += 4 + ml;
            }
            let _ = shs_len;
            let _ = shs;
        }
        if !got_finished {
            tdbg("tdbg: no server Finished\n");
            return false;
        }
        tdbg("tdbg: server Finished ok, sending client Finished\n");

        // --- client Finished ---
        let th3 = sha256(&tr[..trl]);
        let mut cfk = [0u8; 32];
        hkdf_expand_label(&c_hs, "finished", b"", &mut cfk);
        let verify = hmac(&cfk, &th3);
        let mut cf = [0u8; 36];
        cf[0] = 20;
        cf[1] = 0;
        cf[2] = 0;
        cf[3] = 32;
        cf[4..36].copy_from_slice(&verify);
        if !send_record_enc(fd, 0x16, &cf) {
            return false;
        }
        tr[trl..trl + 36].copy_from_slice(&cf);
        trl += 36;

        // --- application traffic secrets ---
        let mut derived2 = [0u8; 32];
        hkdf_expand_label(&hs_secret, "derived", &empty, &mut derived2);
        let master = hkdf_extract(&derived2, &zeros);
        // RFC 8446: the app traffic secrets use the transcript up to and including the
        // server Finished (th3), not the client Finished.
        let th4 = th3;
        let mut c_ap = [0u8; 32];
        let mut s_ap = [0u8; 32];
        hkdf_expand_label(&master, "c ap traffic", &th4, &mut c_ap);
        hkdf_expand_label(&master, "s ap traffic", &th4, &mut s_ap);
        hkdf_expand_label(&c_ap, "key", b"", &mut ck);
        hkdf_expand_label(&c_ap, "iv", b"", &mut civ);
        hkdf_expand_label(&s_ap, "key", b"", &mut sk);
        hkdf_expand_label(&s_ap, "iv", b"", &mut siv);
        TLS_CKEY = ck;
        TLS_CIV = civ;
        TLS_CSEQ = 0;
        TLS_SKEY = sk;
        TLS_SIV = siv;
        TLS_SSEQ = 0;
        TLS_RPOS = 0;
        TLS_RLEN = 0;
        tdbg("tdbg: TLS handshake complete\n");
        true
    }
}

/// Write plaintext to a TLS connection (one encrypted record).
pub unsafe fn tls_write(fd: isize, data: &[u8]) -> isize {
    if !send_record_enc(fd, 0x17, data) {
        return -1;
    }
    data.len() as isize
}

/// Read decrypted application data from a TLS connection.
pub unsafe fn tls_read(fd: isize, out: &mut [u8]) -> isize {
    loop {
        if TLS_RPOS < TLS_RLEN {
            let avail = TLS_RLEN - TLS_RPOS;
            let n = if avail < out.len() { avail } else { out.len() };
            out[..n].copy_from_slice(&TLS_RBUF[TLS_RPOS..TLS_RPOS + n]);
            TLS_RPOS += n;
            return n as isize;
        }
        let mut pt = [0u8; 4096];
        let (ct, n) = match recv_record_enc(fd, &mut pt) {
            Some(v) => v,
            None => return 0,
        };
        if ct == 0x17 {
            TLS_RBUF[..n].copy_from_slice(&pt[..n]);
            TLS_RPOS = 0;
            TLS_RLEN = n;
        }
        // 0x16 (NewSessionTicket) or others: skip and loop
    }
}
