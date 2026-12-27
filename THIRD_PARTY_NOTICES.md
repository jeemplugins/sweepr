# Third-Party Notices

Sweepr is proprietary software licensed under the Sweepr Source-Available License (see `LICENSE`). It includes the open-source components listed below, each governed by its own licence. Nothing in Sweepr's licence limits your rights under these licences.

Full licence texts are included in each component's source package, available from https://crates.io (Rust) and https://www.npmjs.com (JavaScript). This list was generated from `Cargo.lock` and `ui/package.json`.

## Components under the Mozilla Public License 2.0

These components are used unmodified. Their source code is available at the links below, and the full licence text is at https://mozilla.org/MPL/2.0/.

| Component | Version | Source |
|---|---|---|
| cssparser | 0.38.0 | https://github.com/servo/rust-cssparser |
| cssparser-macros | 0.7.1 | https://github.com/servo/rust-cssparser |
| dtoa-short | 0.3.5 | https://github.com/upsuper/dtoa-short |
| option-ext | 0.2.0 | https://github.com/soc/option-ext.git |
| selectors | 0.41.0 | https://github.com/servo/stylo |

## Certificate data under the Community Data License Agreement – Permissive 2.0

Used to verify HTTPS connections to the licence server. The data comes from Mozilla's CA certificate program. Licence text: https://cdla.dev/permissive-2-0/.

| Component | Version | Source |
|---|---|---|
| webpki-root-certs | 1.0.12 | https://github.com/rustls/webpki-roots |
| webpki-roots | 1.0.12 | https://github.com/rustls/webpki-roots |

## JavaScript components shipped in the app

| Component | Licence |
|---|---|
| @tauri-apps/api | Apache-2.0 OR MIT |
| @tauri-apps/plugin-dialog | MIT OR Apache-2.0 |

## Rust components

497 crates, grouped by licence.

<details><summary><b>MIT OR Apache-2.0</b> (219)</summary>

android_system_properties 0.1.7, anyhow 1.0.105, arrayvec 0.7.9, async-broadcast 0.7.2, async-recursion 1.2.0, async-trait 0.1.92, base64 0.21.7, base64 0.23.1, bitflags 2.13.2, block-buffer 0.12.2, bumpalo 3.20.4, camino 1.2.6, cargo-platform 0.3.3, cc 1.14.0, cfg-expr 0.20.11, cfg-if 1.0.5, chrono 0.4.46, cookie 0.18.4, cookie_store 0.22.1, core-foundation 0.10.1, core-foundation-sys 0.8.7, core-graphics 0.25.0, core-graphics-types 0.2.0, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-channel 0.5.17, crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, crossbeam-utils 0.8.23, crypto-common 0.2.2, deranged 0.5.9, digest 0.11.3, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, document-features 0.2.12, dtoa 1.0.11, dyn-clone 1.0.20, either 1.19.0, embed_plist 1.2.2, enumflags2 0.7.12, enumflags2_derive 0.7.12, erased-serde 0.4.11, errno 0.3.15, fdeflate 0.3.7, field-offset 0.3.6, find-msvc-tools 0.1.18, flate2 1.1.11, form_urlencoded 1.2.3, futures-channel 0.3.34, futures-core 0.3.34, futures-executor 0.3.34, futures-io 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.2.17, getrandom 0.3.4, getrandom 0.4.4, glob 0.3.4, hashbrown 0.12.3, hashbrown 0.17.2, heck 0.5.0, hermit-abi 0.5.3, hex 0.4.3, html5ever 0.40.1, http 1.6.0, httparse 1.10.1, hybrid-array 0.4.16, iana-time-zone 0.1.65, iana-time-zone-haiku 0.1.2, idna 1.1.0, ipnet 2.12.3, itoa 1.0.19, jni 0.22.4, jni-macros 0.22.4, jni-sys 0.3.1, jni-sys 0.4.1, jni-sys-macros 0.4.1, js-sys 0.3.107, jsonptr 0.8.2, keyboard-types 0.8.3, libc 0.2.191, litrs 1.1.0, lock_api 0.4.14, log 0.4.35, markup5ever 0.40.0, mime 0.3.18, ndk 0.9.0, ndk-context 0.1.1, ndk-sys 0.6.0+11769913, num-conv 0.2.2, num-traits 0.2.19, once_cell 1.21.4, openssl-probe 0.2.2, ordered-stream 0.2.0, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, piper 0.2.5, pkg-config 0.3.34, png 0.18.1, powerfmt 0.2.1, proc-macro-crate 3.5.0, proc-macro2 1.0.107, quote 1.0.47, rayon 1.12.0, rayon-core 1.13.0, ref-cast 1.0.27, ref-cast-impl 1.0.27, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, reqwest 0.13.5, rustc_version 0.4.1, rustls-pki-types 1.16.0, rustls-platform-verifier 0.7.1, rustls-platform-verifier-android 0.2.0, rustversion 1.0.23, scopeguard 1.2.0, security-framework 3.7.0, security-framework-sys 2.17.0, semver 1.0.28, serde 1.0.230, serde-untagged 0.1.9, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.29.1, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 1.1.3, serde_with 3.25.0, serde_with_macros 3.25.0, serialize-to-javascript 0.1.2, serialize-to-javascript-impl 0.1.2, servo_arc 0.5.0, sha2 0.11.3, shlex 2.0.1, signal-hook-registry 1.4.9, simdutf8 0.1.5, siphasher 1.0.5, smallvec 1.16.6, socket2 0.6.6, softbuffer 0.4.8, stable_deref_trait 1.2.1, string_cache 0.11.0, string_cache_codegen 0.11.2, swift-rs 1.0.9, syn 2.0.119, syn 3.0.10, system-deps 7.0.8, system-deps 9.0.1, tao-macros 0.1.4, tempfile 3.27.0, tendril 0.5.1, thiserror 1.0.69, thiserror 2.0.21, thiserror-impl 1.0.69, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_edit 0.25.21+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, tray-icon 0.27.0, typeid 1.0.3, typenum 1.20.1, unicode-segmentation 1.14.0, ureq 3.6.0, ureq-proto 0.7.2, url 2.5.9, utf8-zero 0.8.1, wasm-bindgen 0.2.130, wasm-bindgen-futures 0.4.80, wasm-bindgen-macro 0.2.130, wasm-bindgen-macro-support 0.2.130, wasm-bindgen-shared 0.2.130, wasm-streams 0.5.0, web-sys 0.3.107, web-time 1.1.0, web_atoms 0.3.0, windows 0.62.2, windows-collections 0.3.2, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.2.1, windows-link 0.101.0, windows-numerics 0.3.1, windows-result 0.4.1, windows-strings 0.5.1, windows-sys 0.45.0, windows-sys 0.52.0, windows-sys 0.61.2, windows-sys 0.101.0, windows-targets 0.42.2, windows-targets 0.52.6, windows-threading 0.2.1, windows-version 0.1.7, windows_aarch64_gnullvm 0.42.2, windows_aarch64_gnullvm 0.52.6, windows_aarch64_msvc 0.42.2, windows_aarch64_msvc 0.52.6, windows_i686_gnu 0.42.2, windows_i686_gnu 0.52.6, windows_i686_gnullvm 0.52.6, windows_i686_msvc 0.42.2, windows_i686_msvc 0.52.6, windows_x86_64_gnu 0.42.2, windows_x86_64_gnu 0.52.6, windows_x86_64_gnullvm 0.42.2, windows_x86_64_gnullvm 0.52.6, windows_x86_64_msvc 0.42.2, windows_x86_64_msvc 0.52.6

</details>

<details><summary><b>MIT</b> (114)</summary>

atk 0.19.0, atk-sys 0.19.0, block2 0.6.2, bytes 1.12.2, cairo-rs 0.22.11, cairo-sys-rs 0.22.9, cargo_metadata 0.23.1, cfb 0.14.0, combine 4.6.10, darling 0.24.1, darling_core 0.24.1, darling_macro 0.24.1, derive_more 2.1.1, derive_more-impl 2.1.1, dlopen2 0.8.2, dlopen2_derive 0.4.3, dom_query 0.30.0, embed-resource 3.0.12, endi 1.1.1, gdk 0.19.0, gdk-pixbuf 0.22.11, gdk-pixbuf-sys 0.22.9, gdk-sys 0.19.0, gdkwayland-sys 0.19.0, gdkx11 0.19.0, gdkx11-sys 0.19.0, gio 0.22.11, gio-sys 0.22.11, glib 0.22.11, glib-macros 0.22.11, glib-sys 0.22.11, gobject-sys 0.22.9, gtk 0.19.0, gtk-sys 0.19.0, gtk3-macros 0.19.0, http-body 1.1.0, http-body-util 0.1.5, hyper 1.13.1, hyper-util 0.1.22, ico 0.6.0, infer 0.22.0, is-docker 0.2.0, is-wsl 0.4.0, javascriptcore-rs 2.1.0, javascriptcore-rs-sys 2.1.0, libredox 0.1.25, memoffset 0.9.1, mio 1.2.6, new_debug_unreachable 1.0.6, objc2 0.6.5, objc2-encode 4.1.0, objc2-foundation 0.3.2, open 5.4.5, pango 0.22.9, pango-sys 0.22.11, phf 0.14.0, phf_codegen 0.14.0, phf_generator 0.14.0, phf_macros 0.14.0, phf_shared 0.14.0, plist 1.10.5, precomputed-hash 0.1.1, quick-xml 0.42.0, redox_syscall 0.5.18, redox_users 0.5.3, rfd 0.18.0, schannel 0.1.31, schemars 0.8.22, schemars 0.9.0, schemars 1.2.3, schemars_derive 0.8.22, simd-adler32 0.3.10, slab 0.4.12, soup3 0.9.0, soup3-sys 0.9.0, strsim 0.11.1, synstructure 0.14.0, sysinfo 0.40.5, tauri-winres 0.3.7, tokio 1.54.1, tokio-util 0.7.20, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.44, tracing-attributes 0.1.32, tracing-core 0.1.37, trash 5.4.0, try-lock 0.2.5, uds_windows 1.2.1, urlencoding 2.1.3, urlpattern 0.6.0, version-compare 0.2.1, vswhom 0.1.0, vswhom-sys 0.1.3, want 0.3.2, webkit2gtk 3.1.0, webkit2gtk-sys 3.1.0, webview2-com 0.39.1, webview2-com-macros 0.8.1, webview2-com-sys 0.39.1, winnow 1.0.5, winreg 0.56.0, x11 2.21.0, x11-dl 2.21.0, zbus 5.19.0, zbus_macros 5.19.0, zbus_names 4.3.5, zcheapstr 1.4.0, zmij 1.0.23, zvariant 5.15.1, zvariant_derive 5.15.1, zvariant_utils 4.2.0

</details>

<details><summary><b>Apache-2.0 OR MIT</b> (53)</summary>

async-channel 2.5.0, async-executor 1.14.1, async-io 2.6.0, async-lock 3.5.0, async-process 2.6.0, async-signal 0.2.15, async-task 4.8.0, atomic-waker 1.1.2, autocfg 1.5.1, bit-set 0.11.1, bit-vec 0.10.2, blocking 1.7.0, cargo_toml 1.0.1, concurrent-queue 2.5.0, const-oid 0.10.3, ctor 1.0.14, equivalent 1.0.3, event-listener 5.4.2, event-listener-strategy 0.5.4, fastrand 2.5.0, futures-lite 2.7.0, idna_adapter 1.2.2, indexmap 1.9.3, indexmap 2.14.2, libappindicator 0.10.0, libappindicator-sys 0.10.0, link-section 0.19.4, muda 0.22.2, ntapi 0.4.3, parking 2.2.1, pin-project-lite 0.2.19, polling 3.12.0, portable-atomic 1.15.0, portable-atomic-util 0.2.8, rustc-hash 2.1.4, simd_cesu8 1.2.1, tauri 2.13.0, tauri-build 2.8.0, tauri-codegen 2.8.0, tauri-macros 2.8.0, tauri-plugin 2.8.0, tauri-plugin-dialog 2.9.0, tauri-plugin-fs 2.8.0, tauri-plugin-opener 2.7.3, tauri-runtime 2.13.0, tauri-runtime-wry 2.13.0, tauri-utils 2.11.0, utf8_iter 1.1.0, utf_types 1.0.0, uuid 1.29.3, window-vibrancy 0.8.1, wry 0.58.2, zeroize 1.9.2

</details>

<details><summary><b>Zlib OR Apache-2.0 OR MIT</b> (20)</summary>

bytemuck 1.25.2, dispatch2 0.3.1, objc2-app-kit 0.3.2, objc2-cloud-kit 0.3.2, objc2-core-data 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-core-image 0.3.2, objc2-core-location 0.3.2, objc2-core-text 0.3.2, objc2-exception-helper 0.1.1, objc2-io-kit 0.3.2, objc2-io-surface 0.3.2, objc2-open-directory 0.3.2, objc2-quartz-core 0.3.2, objc2-ui-kit 0.3.2, objc2-uniform-type-identifiers 0.3.2, objc2-user-notifications 0.3.2, objc2-web-kit 0.3.2, tinyvec 1.13.3

</details>

<details><summary><b>Unicode-3.0</b> (18)</summary>

icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7

</details>

<details><summary><b>Unlicense OR MIT</b> (14)</summary>

aho-corasick 1.1.5, byteorder 1.5.1, jiff 0.2.46, jiff 1.1.1, jiff-core 0.1.8, jiff-core 1.1.1, jiff-static 0.2.46, jiff-static 1.1.1, jiff-tzdb 0.1.10, jiff-tzdb 1.0.0, jiff-tzdb-platform 0.1.3, jiff-tzdb-platform 1.0.0, memchr 2.8.4, winapi-util 0.1.11

</details>

<details><summary><b>MIT/Apache-2.0</b> (11)</summary>

bs58 0.5.1, foreign-types 0.5.0, foreign-types-macros 0.2.4, foreign-types-shared 0.3.1, ident_case 1.0.1, jni 0.21.1, json-patch 5.0.0, version_check 0.9.5, winapi 0.3.9, winapi-i686-pc-windows-gnu 0.4.0, winapi-x86_64-pc-windows-gnu 0.4.0

</details>

<details><summary><b>MPL-2.0</b> (5)</summary>

cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.41.0

</details>

<details><summary><b>Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT</b> (5)</summary>

linux-raw-sys 0.12.1, rustix 1.1.6, wasi 0.11.1+wasi-snapshot-preview1, wasip2 1.0.4+wasi-0.2.12, wit-bindgen 0.57.1

</details>

<details><summary><b>BSD-3-Clause</b> (3)</summary>

alloc-no-stdlib 3.0.0, alloc-stdlib 0.3.0, subtle 2.6.1

</details>

<details><summary><b>Apache-2.0/MIT</b> (3)</summary>

cesu8 1.1.0, dbus 0.9.12, libdbus-sys 0.2.7

</details>

<details><summary><b>ISC</b> (3)</summary>

libloading 0.9.1, rustls-webpki 0.103.17, untrusted 0.9.0

</details>

<details><summary><b>CC0-1.0 OR MIT-0 OR Apache-2.0</b> (2)</summary>

constant_time_eq 0.6.2, dunce 1.0.5

</details>

<details><summary><b>Zlib</b> (2)</summary>

foldhash 0.2.0, zlib-rs 0.6.9

</details>

<details><summary><b>MIT OR Zlib OR Apache-2.0</b> (2)</summary>

miniz_oxide 0.8.9, miniz_oxide 0.9.1

</details>

<details><summary><b>BSD-3-Clause OR MIT OR Apache-2.0</b> (2)</summary>

num_enum 0.7.6, num_enum_derive 0.7.6

</details>

<details><summary><b>MIT OR Apache-2.0 OR LGPL-2.1-or-later</b> (2)</summary>

r-efi 5.3.0, r-efi 7.2.0

</details>

<details><summary><b>MIT OR Apache-2.0 OR Zlib</b> (2)</summary>

raw-window-handle 0.6.2, static_vcruntime 3.0.0

</details>

<details><summary><b>Apache-2.0 OR ISC OR MIT</b> (2)</summary>

rustls 0.23.49, rustls-native-certs 0.8.5

</details>

<details><summary><b>Unlicense/MIT</b> (2)</summary>

same-file 1.0.6, walkdir 2.5.1, walkdir 3.1.0

</details>

<details><summary><b>Apache-2.0</b> (2)</summary>

sync_wrapper 1.0.3, tao 0.38.0

</details>

<details><summary><b>CDLA-Permissive-2.0</b> (2)</summary>

webpki-root-certs 1.0.12, webpki-roots 1.0.12

</details>

<details><summary><b>0BSD OR MIT OR Apache-2.0</b> (1)</summary>

adler2 2.0.1

</details>

<details><summary><b>CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception</b> (1)</summary>

blake3 1.8.9

</details>

<details><summary><b>BSD-3-Clause AND MIT</b> (1)</summary>

brotli 9.1.5

</details>

<details><summary><b>BSD-3-Clause/MIT</b> (1)</summary>

brotli-decompressor 6.4.2

</details>

<details><summary><b>Apache-2.0 AND MIT</b> (1)</summary>

dpi 0.1.2

</details>

<details><summary><b>Apache-2.0 / MIT</b> (1)</summary>

fnv 1.0.7

</details>

<details><summary><b>Apache-2.0 AND ISC</b> (1)</summary>

ring 0.17.14

</details>

<details><summary><b>Apache-2.0 WITH LLVM-exception</b> (1)</summary>

target-lexicon 0.13.5

</details>

<details><summary><b>(MIT OR Apache-2.0) AND Unicode-3.0</b> (1)</summary>

unicode-ident 1.0.27

</details>
