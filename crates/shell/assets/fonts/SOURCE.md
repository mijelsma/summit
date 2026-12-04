# Browser CJK font provenance

`NotoSansCJK-Regular.ttc` is Noto Sans CJK version 2.004, the static Regular
OpenType Collection for Simplified Chinese, Traditional Chinese, Hong Kong,
Japanese, and Korean.

- Upstream: <https://github.com/notofonts/noto-cjk>
- Pinned source: <https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTC/NotoSansCJK-Regular.ttc>
- SHA-256: `b76b0433203017ca80401b2ee0dd69350349871c4b19d504c34dbdd80541690a`
- Uncompressed size: 19,484,784 bytes
- Measured Brotli size at quality 5: 13,599,598 bytes
- License: SIL Open Font License 1.1; see `LICENSE-NOTO-CJK`

The collection is embedded only in the WASM shell because browser GPUI cannot
discover operating-system fonts. Native targets continue to use platform fonts.
Keep the source, checksum, measured payload impact, and license synchronized when
upgrading or replacing the asset.
