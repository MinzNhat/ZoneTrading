<p align="center">
  <img src="assets/brand/zonetrading-icon.png" alt="ZoneTrading" height="88">
</p>

<h1 align="center">ZoneTrading</h1>

<p align="center">
  <strong>Chart miễn phí, mã nguồn mở: order flow, giao dịch MT5 và trợ lý AI tự thao tác trên chart.</strong><br>
  Footprint và heatmap thanh khoản, Pine Script v4 đến v6, MetaTrader 5 của chính bạn, và Zoni, trợ lý
  tự mở cài đặt và vẽ phân tích bằng con trỏ riêng. Chạy trên Windows, Android và web.
</p>

<p align="center">
  <a href="https://zonetrading.zone-trading.workers.dev"><strong>Dùng thử trên trình duyệt</strong></a> &nbsp;·&nbsp;
  <a href="https://github.com/MinzNhat/ZoneTrading/releases/latest">Tải về</a> &nbsp;·&nbsp;
  <a href="#vì-sao-chọn-zonetrading">Vì sao chọn ZoneTrading</a> &nbsp;·&nbsp;
  <a href="docs/self-hosting.md">Tự host</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a> &nbsp;·&nbsp;
  <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/MinzNhat/ZoneTrading/releases/latest"><img alt="Phiên bản mới nhất" src="https://img.shields.io/github/v/release/MinzNhat/ZoneTrading?label=release&color=10B981&style=flat-square"></a>
  <a href="https://github.com/MinzNhat/ZoneTrading/releases"><img alt="Lượt tải" src="https://img.shields.io/github/downloads/MinzNhat/ZoneTrading/total?style=flat-square&color=0EA5E9"></a>
  <a href="https://github.com/MinzNhat/ZoneTrading/stargazers"><img alt="Star" src="https://img.shields.io/github/stars/MinzNhat/ZoneTrading?style=flat-square&color=F59E0B"></a>
  <a href="LICENSE"><img alt="Giấy phép AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-2563EB?style=flat-square"></a>
  <img alt="Windows | Android | Web" src="https://img.shields.io/badge/Windows%20%7C%20Android%20%7C%20Web-lightgrey?style=flat-square">
  <img alt="Viết bằng Rust và Makepad" src="https://img.shields.io/badge/Rust%20%2B%20Makepad-DEA584?style=flat-square&logo=rust&logoColor=black">
</p>

<p align="center">
  <img src="docs/images/zoni-multi-agent.webp" alt="Workspace đa chart XAUUSD với phân tích Zoni vẽ trên chart" width="100%">
</p>

## Vì sao chọn ZoneTrading

- **Order flow miễn phí.** Footprint (bid x ask, delta, POC, imbalance), heatmap thanh khoản kiểu
  Bookmap và volume bubble, từ độ sâu MT5 thật hoặc sổ lệnh Binance.
- **Giao dịch trên MT5 của bạn.** Một connector nhỏ nối MT5 trên máy bạn, để chart, điện thoại hay
  trình duyệt đặt và quản lý lệnh trên tài khoản đó. Thông tin đăng nhập MT5 không rời máy bạn.
- **Pine Script chạy ngay trên máy bạn.** Engine tự viết cho Pine v4 đến v6: plot, bảng, hình vẽ và
  strategy. Không gửi code đi đâu cả.
- **Zoni, AI tự thao tác trên app.** Nhờ dựng workspace, đổi khung hay phân tích: con trỏ riêng của
  Zoni tự mở menu và vẽ bằng công cụ thật. Dùng API key của bạn hoặc bất kỳ MCP client nào. Zoni không
  bao giờ đặt lệnh.
- **Của bạn, bạn tự chạy.** AGPL-3.0, không khoá tính năng trả phí. Tự host cho mình và vài người
  bạn, hoặc dùng thử bản demo chung trên trình duyệt.

| | ZoneTrading | Nền tảng chart trả phí thông thường |
|---|---|---|
| Giá | Miễn phí, mã nguồn mở (AGPL-3.0) | Gói tháng; order flow ở gói cao |
| Footprint và heatmap thanh khoản | Có sẵn | Gói cao hoặc tiện ích mua thêm |
| Giao dịch MetaTrader 5 trên chart | Có sẵn, qua máy của bạn | Thường không có |
| Pine Script | Chạy trên máy bạn (v4 đến v6) | Chạy trên máy chủ của hãng |
| AI thao tác app (MCP) | Có sẵn, dùng key của bạn | Không có |
| Dữ liệu của bạn | Trên máy chủ của bạn | Trên cloud của hãng |

ZoneTrading là dự án độc lập, không liên kết với TradingView hay MetaQuotes.

## Tính năng

- **Đa chart chuyên sâu.** 24 khung thời gian, tối đa 16 chart mỗi workspace, mỗi chart có mã,
  khung thời gian, chỉ báo và hình vẽ riêng. Replay nến đồng bộ nhiều chart có chọn ngày giờ và
  62 công cụ vẽ.
- **Order flow &amp; Thanh khoản.** **Liquidity Heatmap** nội suy mượt bằng GPU (kiểu Bookmap),
  **Footprint** (Bid x Ask, Delta, POC, Imbalances, cửa sổ hover cho cả MT5 và Binance Spot /
  Futures trực tiếp), **Volume Bubbles** và sổ lệnh DOM trực tiếp.
- **Bản đồ thị trường (Market Map).** Bản đồ **Treemap** và **Voronoi** trực quan cho Crypto
  Spot, Crypto Futures, Chứng khoán Mỹ và Chứng khoán Việt Nam - bấm vào bất kỳ ô nào để mở
  thẳng chart của mã đó.
- **Trang tin tức đa thị trường (News Terminal).** Tổng hợp tin nóng Crypto, Vĩ mô, Chứng khoán
  và Việt Nam kèm Lịch kinh tế; tự động lọc và hiển thị mốc tin quan trọng đúng cặp tiền ngay
  trên chart.
- **Pine Script.** Engine tự viết cho Pine v4 đến v6: plot, bảng nổi, line, label, box, polyline,
  strategy và công cụ Position của app. Trình soạn có gập code, định dạng, báo lỗi khi chạy (có
  nút copy nhanh) và tài liệu song ngữ.
- **Zoni AI &amp; MCP.** Trợ lý có con trỏ động riêng: mở cài đặt, đổi mã và khung thời gian,
  dựng workspace, viết Pine và vẽ phân tích bằng chính công cụ của app, qua API key của bạn hoặc
  bất kỳ MCP client nào (Claude, Cursor, Antigravity). Zoni không bao giờ đặt lệnh.
- **MT5 của chính bạn &amp; Khớp lệnh nhanh.** Connector chạy cạnh MT5 trên máy Windows và nối
  với server của bạn để điện thoại hay trình duyệt giao dịch trên tài khoản đó. Mật khẩu MT5
  không rời khỏi máy. Lệnh đi qua EA MQL5 bất đồng bộ, đóng lệnh theo nhóm 1 chạm và kéo SL/TP
  ngay trên chart.

## Hỗ trợ nền tảng

| Nền tảng | Mức hỗ trợ | Ghi chú |
|---|---|---|
| **Windows 10 / 11** | Chính thức (khuyên dùng) | Có sẵn bộ cài (`ZoneTradingAdmin-Setup.exe` &amp; `ZoneTradingConnector-Setup.exe`), app native chạy GPU và kết nối MT5 đầy đủ. |
| **Web (Trình duyệt)** | Chính thức | Chạy qua WebAssembly + WebGL2 trên trình duyệt máy tính &amp; điện thoại, kết nối về máy chủ Windows của bạn. |
| **Android (APK)** | Hỗ trợ (cần Windows host) | App giao dịch và xem chart trên điện thoại. Cần một **máy Windows chạy ZoneTrading Admin** để tạo/phân phối file APK và làm máy chủ kết nối. |
| **Linux &amp; macOS** | Cộng đồng / tự build | Client chart Rust (`zt-app`) và server Python (`services/core`, không có MT5 Windows) có thể tự biên dịch từ mã nguồn; người dùng tự build và duy trì trên máy của mình. |

## Hướng dẫn nhanh (Không cần biết code)

Trên Windows, bạn chỉ cần 3 bước:

1. Tải **`ZoneTradingAdmin-Setup-<version>.exe`** tại
   [GitHub Releases](https://github.com/MinzNhat/ZoneTrading/releases/latest) và cài đặt như
   phần mềm bình thường.
2. Mở **ZoneTrading Admin**, làm theo vài bước hướng dẫn để tạo tài khoản chủ máy chủ và gắn
   MT5 trên máy (hoặc xem ngay Binance / Chứng khoán VN mà không cần MT5).
3. Bấm **Mở bản Web** để dùng ngay, hoặc vào tab **Chia sẻ** / **App cho người dùng** trong
   Admin để lấy link truy cập từ xa hoặc tải file APK cho điện thoại Android.

> Muốn nối thêm MT5 từ một **máy Windows khác** (cho chính bạn hoặc thành viên được mời)? Cài
> **`ZoneTradingConnector-Setup.exe`** trên máy đó rồi dán mã kết nối lấy từ mục **Tài khoản
> &amp; MT5** trong app. Xem hướng dẫn đầy đủ tại [docs/self-hosting.md](docs/self-hosting.md).

## Hình ảnh

<table>
  <tr>
    <td width="50%"><img src="docs/images/heatmap.webp" alt="Heatmap thanh khoản lệnh chờ phía sau nến BTCUSDT"><br><sub>Heatmap thanh khoản, sổ lệnh trực tiếp cạnh trục giá (ảnh dùng dữ liệu mẫu)</sub></td>
    <td width="50%"><img src="docs/images/footprint.webp" alt="Footprint chart with bid and ask volume per price"><br><sub>Footprint từ độ sâu thị trường MT5 thật</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/smc.webp" alt="Smart money study with order blocks, fair value gaps, BOS and CHoCH"><br><sub>Cấu trúc thị trường, order block và FVG, viết bằng Pine</sub></td>
    <td><img src="docs/images/pine.webp" alt="Pine editor with code folding and a compiled script"><br><sub>Trình soạn Pine: gập code, định dạng, tài liệu song ngữ</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/replay.webp" alt="Replay across three charts of the same symbol"><br><sub>Replay trên nhiều chart cùng lúc</sub></td>
    <td><img src="docs/images/search.webp" alt="Symbol search with sources and market tags"><br><sub>Tìm mã (Ctrl K) trên mọi nguồn</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/market-map-treemap.webp" alt="Bản đồ thị trường Crypto Futures dạng Treemap"><br><sub>Bản đồ thị trường: Treemap Crypto, Chứng khoán Mỹ &amp; VN</sub></td>
    <td><img src="docs/images/market-map-voronoi.webp" alt="Bản đồ thị trường Chứng khoán Mỹ dạng Voronoi"><br><sub>Bản đồ thị trường dạng Voronoi trực quan</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/news-terminal.webp" alt="Trang tin tức dạng báo cùng Lịch kinh tế"><br><sub>Trang tin tức dạng báo &amp; Lịch kinh tế</sub></td>
    <td><img src="docs/images/zoni-multi-agent.webp" alt="Đa khung XAUUSD với trợ lý Zoni vẽ phân tích"><br><sub>Đa chart cùng trợ lý Zoni AI vẽ phân tích</sub></td>
  </tr>
</table>

## Số liệu &amp; Benchmark thực tế

Đo trực tiếp ở chế độ `--release` trên Intel Core i5-12400F / 32 GB RAM / Windows 10 (có thể tự
chạy lại bằng `cargo run --release -p zt-studies --example bench_suite`):

| Hạng mục | Kết quả đo thực tế |
|---|---|
| Kiểm thử tự động (Rust + Python Core &amp; Connector, gồm chaos test MT5 &amp; Pine golden tests) | 865 tests pass |
| Vẽ chart 30,000 nến (Windows GPU) | 16.7 ms/frame (60 fps), ~0.25 ms draw |
| Đa chart Pine MTF nặng (1 / 4 / 8 / 16 chart x 4,000 nến) | 30.6 / 121.8 / 306.6 / 489.5 ms lần đầu (2.3 / 8.2 / 16.0 / 30.4 ms mỗi tick) |
| 20 chỉ báo native chạy đồng thời (4,000 nến, 35 plots) | 1.48 ms |
| Pine MTF nặng (20,000 nến, worker thread nền) | 150.49 ms lần đầu / 9.43 ms mỗi tick live |
| Footprint (50,000 dòng) + Heatmap (600 depth diffs) | 0.86 ms (FP) / 16.01 ms (HM) |
| Replay tốc độ cao (500 bước @ 2,000 nến) | 0.023 ms/nến (43,436 nến/s) |
| Giá bid/ask watchlist, các dòng Binance đang thấy (đẩy qua một socket) | có giá sau ~2 giây (trước ~6 giây) |
| Lệnh tới terminal MT5 khi đang đọc giá | được gửi đầu hàng đợi (trước phải chờ tới 8 lần đọc / 250 ms) |
| Gói WebAssembly &amp; CI đa nền tảng | 22.54 MB raw + workflow smoke test Windows / Web Chromium / Android |

Tài liệu kỹ thuật &amp; kiểm chứng:
[An toàn khớp lệnh MT5](docs/execution-safety.md) ·
[Tương thích Pine Script](docs/pine-compatibility.md) ·
[Độ chính xác dữ liệu](docs/market-data.md) ·
[Benchmark chi tiết](docs/benchmarks.md) ·
[Cài đặt MCP](docs/mcp.md)

## Bắt đầu

```sh
git clone https://github.com/MinzNhat/ZoneTrading.git
cd ZoneTrading
python scripts/setup_sdk.py
cargo check --workspace
cargo test --workspace
python scripts/check_layers.py
```

## Tự build

Trên Windows cần Rust 1.100+, Python 3.11+ và Inno Setup 6 (chỉ để làm bộ cài):

```powershell
python scripts/setup_sdk.py
cargo install --path third_party/makepad/sdk/tools/cargo_makepad --locked
python -m venv .venv
.\.venv\Scripts\pip install -e "services/core[dev]" -e "services/connector[dev]" pyinstaller pefile pillow pystray
.\.venv\Scripts\python packaging/build_release.py --skip apk
```

Bộ cài Admin nằm ở `target/release-pack`. Ký APK Android và các tuỳ chọn khác: xem
[packaging/README.md](packaging/README.md).

## Tự host

Server tự host là của riêng bạn: chủ server và tối đa năm thành viên được mời. Không có đăng ký
công khai. Xem [docs/self-hosting.md](docs/self-hosting.md).

## Hỗ trợ

- **Báo lỗi và đề xuất tính năng**: [GitHub Issues](https://github.com/MinzNhat/ZoneTrading/issues)
- **Lỗi bảo mật**: báo riêng, xem [SECURITY.md](SECURITY.md)
- **Dùng thử**: [zonetrading.zone-trading.workers.dev](https://zonetrading.zone-trading.workers.dev)

## Lịch sử star

<p align="center">
  <a href="https://starhistory.link/MinzNhat/ZoneTrading">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://starhistory.link/MinzNhat/ZoneTrading.svg?style=dark&theme=cyan" />
      <source media="(prefers-color-scheme: light)" srcset="https://starhistory.link/MinzNhat/ZoneTrading.svg?style=light&theme=cyan" />
      <img alt="Biểu đồ lịch sử star" src="https://starhistory.link/MinzNhat/ZoneTrading.svg?style=dark&theme=cyan" width="760" />
    </picture>
  </a>
</p>

## Giấy phép

Phần mềm tự do theo [GNU AGPL v3.0](LICENSE). Nếu bạn chạy bản đã sửa cho người khác dùng qua
mạng, bạn phải cung cấp mã nguồn của bản đó cho họ. Tên ZoneTrading, logo và nhân vật Zoni không
thuộc giấy phép AGPL; xem [NOTICE](NOTICE).

## Lưu ý

ZoneTrading là công cụ, không phải lời khuyên đầu tư. Phân tích của Zoni chỉ để tham khảo. Giao
dịch có rủi ro; hãy thử trên tài khoản demo trước.

---

<div align="center">
  <p>Làm bằng cả tấm lòng bởi MinzNhat</p>
  <p>
    <a href="https://github.com/MinzNhat/ZoneTrading">Tặng sao trên GitHub</a> •
    <a href="https://zonetrading.zone-trading.workers.dev">Xem trang web</a>
  </p>
</div>
