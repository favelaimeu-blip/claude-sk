# Third-Party Licenses & Notices

`claude-sk` is licensed under the GNU General Public License v3.0 (`LICENSE`).
Pre-built releases and local development builds rely on the following upstream open-source projects:

| Component | Upstream Repository | License | Usage |
| :--- | :--- | :--- | :--- |
| **mihomo** | https://github.com/MetaCubeX/mihomo | GPL-3.0 | Local split-tunneling routing core executed as an isolated sidecar binary (`127.0.0.1:17890`). Official upstream binaries are fetched unmodified via `scripts/fetch-runtime.*`. |
| **meta-rules-dat** | https://github.com/MetaCubeX/meta-rules-dat | GPL-3.0 / CC-BY-SA-4.0 (GeoLite2 / Loyalsoldier rules) | Offline `geoip.dat`, `geosite.dat`, and `country.mmdb` databases for local domain and GeoIP split routing. |
| **Tauri v2** | https://github.com/tauri-apps/tauri | Apache-2.0 / MIT | Cross-platform desktop shell, native tray integration, and Rust IPC runtime. |
| **React** | https://github.com/facebook/react | MIT | Frontend UI library. |
| **Tailwind CSS** | https://github.com/tailwindlabs/tailwindcss | MIT | Utility CSS framework. |
| **Zustand** | https://github.com/pmndrs/zustand | MIT | Lightweight frontend state store. |
| **Lucide** | https://github.com/lucide-icons/lucide | ISC | UI icons. |
| **Tokio / Reqwest / Serde** | https://crates.io | MIT / Apache-2.0 | Rust async runtime, HTTP probes, and serialization. |

If you redistribute pre-built `claude-sk` packages containing the `mihomo` binary, you must preserve the GPL-3.0 license (`LICENSE`) and this attribution notice in accordance with the GNU General Public License v3.0.
