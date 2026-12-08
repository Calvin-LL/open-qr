# oqr-wxing

The QR decoder inside [oqr](https://github.com/Calvin-LL/oqr). Use `oqr`
instead of depending on this crate directly.

This is a patched copy of [wxing](https://github.com/wilinz/wxing) 0.1.0, the
Apache-2.0 Rust port of the ZXing fork that WeChat's scanner uses. It adds
oqr's finder geometry and perspective fixes, mirrored-code handling, the
sampled module matrix and per-segment metadata. See [NOTICE](NOTICE).
