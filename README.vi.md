<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo-dark-app.png">
    <img src="assets/brand/logo-light-app.png" alt="ZoneTrading" height="56">
  </picture>
</p>

<p align="center">
  App chart và giao dịch mã nguồn mở viết bằng Rust, cho Windows, Android và web.<br>
  Dùng MT5 của chính bạn, có engine Pine Script riêng, và Zoni, trợ lý tự thao tác trên chart.
</p>

<p align="center"><a href="README.md">English</a></p>

<p align="center">
  <img src="docs/images/landing-vi.webp" alt="ZoneTrading: chart miễn phí trên Windows, Android và web" width="100%">
</p>

---

> **Trạng thái.** Đây là nhà mới của ZoneTrading. App vẫn chạy ở repo trước và đang được chuyển
> sang đây từng crate một; xem [docs/migration/plan.md](docs/migration/plan.md).

## Tính năng

- **Chart.** 24 khung thời gian, tối đa 16 chart mỗi workspace, mỗi chart có symbol, khung thời
  gian, chỉ báo và hình vẽ riêng. Replay nến có chọn ngày giờ. 62 công cụ vẽ.
- **Một mã nguồn, ba nền tảng.** Windows, Android và trình duyệt (WebAssembly) dùng chung toàn bộ
  app. Workspace, hình vẽ, cài đặt và lệnh giả lập đồng bộ theo tài khoản.
- **MT5 của chính bạn.** Connector chạy cạnh MT5 trên máy bạn và nối nó với server của bạn. Điện
  thoại hay trình duyệt sẽ giao dịch trên tài khoản đó. Mật khẩu MT5 không rời khỏi máy.
- **Khớp lệnh nhanh.** Lệnh đi qua một EA trong MT5, gửi bất đồng bộ, tự chuyển sang đường dự
  phòng khi EA chưa sẵn sàng. Đóng tất cả, lệnh lời, lệnh lỗ hay lệnh chờ trong một lần bấm; kéo
  SL/TP ngay trên chart.
- **Pine Script.** Engine tự viết cho Pine v4 đến v6: plot, bảng nổi, line, label, box, polyline,
  strategy và công cụ Position của app. Trình soạn có gập code, định dạng, báo lỗi khi chạy và
  tài liệu song ngữ.
- **Zoni.** Trợ lý có con trỏ riêng: mở cài đặt, đổi symbol và khung thời gian, dựng workspace,
  viết Pine và vẽ phân tích bằng chính công cụ của app, qua API key AI của bạn hoặc bất kỳ MCP
  client nào. Zoni không bao giờ đặt lệnh.
- **Order flow.** Footprint và heatmap thanh khoản từ độ sâu thị trường MT5 thật.

## Hình ảnh

<table>
  <tr>
    <td width="50%"><img src="docs/images/smc.webp" alt="Smart money study with order blocks, fair value gaps, BOS and CHoCH"><br><sub>Cấu trúc thị trường, order block và FVG, viết bằng Pine</sub></td>
    <td width="50%"><img src="docs/images/footprint.webp" alt="Footprint chart with bid and ask volume per price"><br><sub>Footprint từ độ sâu thị trường MT5 thật</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/pine.webp" alt="Pine editor with code folding and a compiled script"><br><sub>Trình soạn Pine: gập code, định dạng, tài liệu song ngữ</sub></td>
    <td><img src="docs/images/replay.webp" alt="Replay across three charts of the same symbol"><br><sub>Replay trên nhiều chart cùng lúc</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/search.webp" alt="Symbol search with sources and market tags"><br><sub>Tìm mã (Ctrl K) trên mọi nguồn</sub></td>
    <td><img src="docs/images/settings.webp" alt="Cài đặt chart dialog"><br><sub>Cài đặt chart</sub></td>
  </tr>
</table>

## Bắt đầu

```sh
git clone https://github.com/MinzNhat/ZoneTrading.git
cd ZoneTrading
python scripts/setup_sdk.py
cargo check --workspace
cargo test --workspace
python scripts/check_layers.py
```

## Tự host

Server tự host là của riêng bạn: chủ server và tối đa năm thành viên được mời. Không có đăng ký
công khai. Xem [docs/self-hosting.md](docs/self-hosting.md).

## Giấy phép

Phần mềm tự do theo [GNU AGPL v3.0](LICENSE). Nếu bạn chạy bản đã sửa cho người khác dùng qua
mạng, bạn phải cung cấp mã nguồn của bản đó cho họ. Tên ZoneTrading, logo và nhân vật Zoni không
thuộc giấy phép AGPL; xem [NOTICE](NOTICE).

## Lưu ý

ZoneTrading là công cụ, không phải lời khuyên đầu tư. Phân tích của Zoni chỉ để tham khảo. Giao
dịch có rủi ro; hãy thử trên tài khoản demo trước.
