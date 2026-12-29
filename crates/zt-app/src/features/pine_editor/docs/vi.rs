//! Tài liệu Pine bằng tiếng Việt.
use super::Texts;

pub const TEXTS: Texts = Texts {
    title: "Tài liệu Pine Script",
    search: "Tìm hàm và giá trị",
    export: "Xuất PDF",
    page: "Trang",
    nothing: "Không có mục nào khớp.",
    generated: "Những gì engine Pine của ZoneTrading chạy được. Tham số của hàm theo tài liệu \
                Pine Script v6 của TradingView; (…) nghĩa là các tham số quen thuộc của hàm đó.",
    functions: "Hàm",
    values: "Giá trị",
    format: "Định dạng và chạy",
    wrap: "Xuống dòng dòng dài",
    open: "Mở file .pine",
    save: "Lưu thành file .pine",
    docs: "Tài liệu Pine",
    guide: "Hướng dẫn",
    tour: &[
        (
            "Chào bạn, mình là Zoni!",
            "Đây là Pine Editor. Viết hoặc dán script vào đây là nó chạy trên chart này. \
             Để mình dẫn bạn đi một vòng nhé.",
        ),
        (
            "Vùng code",
            "Số dòng bên trái, từ khoá Pine có màu, và tên hàm được gợi ý khi gõ. Ctrl+F để \
             tìm chữ.",
        ),
        (
            "Định dạng",
            "Code dán vào bị lệch lề hay dính rác từ AI? Định dạng sắp lại theo kiểu Pine, \
             rồi kiểm tra và chạy luôn.",
        ),
        (
            "Xuống dòng",
            "Dòng dài được ngắt ở mép để đọc mà không phải kéo ngang.",
        ),
        (
            "Mở và lưu",
            "Nạp file .pine hoặc .txt từ máy, hoặc lưu script này ra file .pine.",
        ),
        (
            "Tài liệu",
            "Mọi thứ engine này chạy được, chia theo chủ đề. Xuất PDF gom hết vào một file, \
             tiện để nhờ AI khác viết script chạy được ở đây.",
        ),
        (
            "Kết quả kiểm tra",
            "Sau khi kiểm tra, dòng này báo script biên dịch thành công hoặc lỗi ở đâu. Bấm \
             vào lỗi để nhảy tới dòng đó.",
        ),
        (
            "Áp dụng",
            "Áp dụng đưa script lên chart. Ctrl+Enter trong vùng code cũng vậy.",
        ),
        (
            "Cần mình nữa không?",
            "Bấm dấu chấm hỏi bất cứ lúc nào để xem lại tour này. Code vui nhé!",
        ),
    ],
    tabs: &[
        (
            "overview",
            "Tổng quan",
            &[
                "ZoneTrading chạy Pine Script bằng engine riêng, viết từ tài liệu Pine v4–v6 \
                 công khai. Script chạy ngay trên máy này, trong app: không chạy như code web \
                 và không chạm được tới tài khoản, broker, lệnh hay file của bạn.",
                "Hãy ghi //@version=6 ở dòng đầu. Script v1–v4 được nâng cấp tự động (đổi tên \
                 hàm, transp, when=) và editor báo những gì đã đổi.",
                "Code dán từ trang chat và công cụ AI được sửa trước khi chạy: khối code \
                 Markdown, dấu nháy cong, xuống dòng bị escape, && || và !, dấu chấm phẩy, \
                 chú thích /* */, True/False/None/elif và khối thụt 2 dấu cách. Nút Định dạng \
                 sắp lại cả script theo kiểu thụt 4 dấu cách của Pine.",
                "Script chạy một lần trên lịch sử chart (tối đa 20.000 nến mới nhất), sau đó \
                 mỗi giá mới chỉ tính lại nến đang chạy, như TradingView: thay đổi của nến đó \
                 được hoàn lại cho tới khi nến đóng, trừ biến varip.",
                "Giới hạn: mã nguồn 200.000 ký tự, mỗi mảng 100.000 phần tử, mỗi loại line, \
                 label, box giữ 2.500 cái mới nhất, và giới hạn thời gian để dừng vòng lặp \
                 chạy mãi với thông báo \"The script takes too long\".",
                "Chưa có: import thư viện đã đăng trên TradingView, và dữ liệu cơ bản \
                 (request.financial, earnings, dividends, splits, economic, quandl, seed trả \
                 về na để phần còn lại của script vẫn chạy).",
            ],
        ),
        (
            "language",
            "Ngôn ngữ",
            &[
                "Câu lệnh và kiểu của Pine: var và varip, gán lại :=, if/else, switch có và \
                 không có biểu thức, for … to … by, for … in trên mảng và map, while, break \
                 và continue, toán tử ?:, tuple [a, b] = f(), toán tử lịch sử x[1], hàm tự \
                 viết với =>, kiểu tự định nghĩa (type), enum và method.",
                "Khối lệnh thụt 4 dấu cách. Dòng viết tiếp dòng trước được thụt một số dấu \
                 cách không chia hết cho 4.",
            ],
        ),
        (
            "ta",
            "Phân tích kỹ thuật",
            &[
                "Nhóm ta: đường trung bình, dao động, dải, tín hiệu và thống kê trên một chuỗi. \
                 Mỗi lời gọi giữ lịch sử riêng, nên gọi hàm ta trong if hay vòng lặp vẫn tính \
                 đúng trên những nến mà nó được chạy tới, như TradingView.",
            ],
        ),
        (
            "math",
            "Toán, chuỗi & màu",
            &[
                "math làm việc với số và chuỗi giá trị. str tạo và đọc chữ: str.format hiểu \
                 {0}, {0,number,#.##} và các mẫu tương tự, str.format_time nhận múi giờ, \
                 str.match dùng biểu thức chính quy. Màu viết #RRGGBB hoặc #RRGGBBAA, hoặc \
                 dùng color.new và color.rgb.",
            ],
        ),
        (
            "collections",
            "Mảng, ma trận & map",
            &[
                "array<T>, matrix<T> và map<K, V> với mọi kiểu, kể cả hình vẽ và kiểu tự định \
                 nghĩa. Có thể gọi method ngay trên đối tượng: a.push(x), m.get(0, 0), \
                 mp.put(k, v).",
            ],
        ),
        (
            "plots",
            "Vẽ chuỗi (plot)",
            &[
                "plot vẽ một chuỗi thành đường, bậc thang, vùng, histogram, cột, chấm tròn \
                 hoặc dấu cộng; fill tô giữa hai plot hoặc hai hline; bgcolor và barcolor tô \
                 màu chart; plotshape, plotchar, plotarrow, plotcandle và plotbar vẽ ký hiệu \
                 và nến.",
                "Chỉ báo có overlay=false có khung riêng dưới chart. force_overlay=true trên \
                 một plot hay hình vẽ vẫn vẽ nó đè lên nến.",
            ],
        ),
        (
            "drawings",
            "Hình vẽ & bảng",
            &[
                "Các đối tượng line, label, box, linefill và polyline, đặt theo số thứ tự nến, \
                 theo thời gian (xloc.bar_time) hoặc bằng chart.point. Đối tượng sửa được sau \
                 khi tạo và bị xoá khi script giữ quá giới hạn.",
                "Bảng nổi trên chart tại vị trí của nó: ô có màu, cỡ chữ, căn lề, tooltip và \
                 gộp được. Bảng thu gọn được chỉ còn tiêu đề, kéo được, và dời bằng phím mũi \
                 tên khi con trỏ ở trên bảng (giữ Shift để dời xa hơn).",
            ],
        ),
        (
            "inputs",
            "Input",
            &[
                "Input hiện trong phần cài đặt của chỉ báo, theo group và inline như \
                 TradingView. Giá trị được lưu cùng chart và giữ lại khi sửa script.",
            ],
        ),
        (
            "data",
            "Dữ liệu & thời gian",
            &[
                "request.security đọc mã và khung thời gian khác từ các nguồn dữ liệu của app \
                 (lookahead và gaps như TradingView), request.security_lower_tf trả về mảng \
                 giá trị của khung nhỏ hơn và request.currency_rate đổi tiền tệ. Khi Replay, \
                 script chỉ thấy các nến đã đóng trước con trỏ Replay.",
                "ticker.heikinashi được tính từ nến; ticker Renko, Kagi, line break và \
                 point & figure đọc nến thường.",
            ],
        ),
        (
            "strategy",
            "Chiến lược",
            &[
                "Chiến lược được mô phỏng trên chart: vào và thoát lệnh market, limit, stop, \
                 pyramiding, chốt một phần, phí giao dịch và vốn ban đầu, có mũi tên tại điểm \
                 khớp và các số liệu kết quả. Không lệnh nào được gửi tới broker.",
                "Giới hạn rủi ro chạy như TradingView: strategy.risk.allow_entry_in, \
                 max_position_size, max_intraday_filled_orders, max_intraday_loss, \
                 max_drawdown và max_cons_loss_days. Khi chạm một giới hạn, mọi lệnh đang mở \
                 bị đóng, lệnh chờ bị huỷ và không mở lệnh mới cho hết ngày (số lệnh khớp và lỗ \
                 trong ngày, ngày tính theo UTC) hoặc mãi mãi (sụt giảm vốn và chuỗi ngày lỗ).",
            ],
        ),
        (
            "alerts",
            "Cảnh báo & lúc chạy",
            &[
                "Tin nhắn alert() hiện thành thông báo trong app (và trên Android là thông báo \
                 hệ thống khi bạn bật). alertcondition được chấp nhận. log.* được chấp nhận và \
                 bỏ qua; runtime.error dừng script với nội dung của nó.",
            ],
        ),
        (
            "zt_extensions",
            "Phần mở rộng ZoneTrading",
            &[
                "Phần mở rộng riêng của ZoneTrading: script dùng zt.position sẽ KHÔNG chạy được trên \
                 TradingView. Nếu cần script chạy trên TradingView, hãy vẽ vùng bằng box/line/label.",
                "zt.position vẽ công cụ Position chỉ đọc (vùng lời/lỗ, đường entry/SL/TP, vùng tiến độ \
                 và nhãn thống kê) giống hệt công cụ Position vẽ tay. Không lưu vào bộ hình vẽ tài khoản, \
                 object tree hay undo. Giới hạn số lượng bằng max_positions_count trong indicator()/strategy() \
                 (mặc định 50, tối đa 500; vượt sẽ xoá cái cũ nhất).",
                "Giá trị mặc định của zt.position.new(entry, stop, ...): bắt buộc entry và stop; \
                 target = entry ± reward_risk * |entry - stop| (reward_risk = 2.0, lock_reward_risk = false); \
                 side tự suy (stop < entry là \"long\", ngược lại \"short\"); \
                 x1 = bar_index, x2 = x1 + 20, xloc = xloc.bar_index, extend_from_current = false; \
                 profit_color = #089981, loss_color = #f23645, profit_opacity = 0.16, loss_opacity = 0.16, \
                 fill_style = \"gradient\" (\"gradient\"|\"solid\"), show_fills = true, show_borders = true, border_opacity = 0.38; \
                 entry_line_color = #787b86, entry_line_width = 0.5, entry_line_style = line.style_dashed; \
                 stop_line_width = 0.5, stop_line_style = line.style_solid, stop_line_visible = true; \
                 target_line_width = 0.5, target_line_style = line.style_solid, target_line_visible = true; \
                 show_progress_fill = true, progress_opacity = 0.8, progress_width = 1.0; \
                 show_prices = true, show_risk_reward = true, show_ticks = false, show_percent = true, \
                 show_cash = true, show_quantity = true, show_pnl = true, show_status = true, \
                 stats_visibility = \"always\" (\"always\"|\"off\"), stats_format = \"full\" (\"full\"|\"compact\"), \
                 axis_labels = \"off\" (\"off\"|\"all\"), font_size = 11.0; \
                 account_size = 0, risk_mode = \"percent\" (\"percent\"|\"cash\"|\"quantity\"), risk_pct = 1.0, \
                 risk_amount = 100.0, quantity = 1.0, lot_size = 1.0, point_value = 1.0, tick_size = syminfo.mintick, \
                 leverage = 1.0, commission_per_lot = 0.0, slippage_ticks = 0.0, quantity_step = 0.01, quantity_precision = 2.",
                "Ví dụ:\n\
                 //@version=6\n\
                 indicator(\"EMA Cross Position\", overlay = true, max_positions_count = 20)\n\
                 fast = ta.ema(close, 9)\n\
                 slow = ta.ema(close, 21)\n\
                 atr = ta.atr(14)\n\
                 plot(fast, \"EMA 9\", color = #2962ff)\n\
                 plot(slow, \"EMA 21\", color = #ff9800)\n\
                 if ta.crossover(fast, slow)\n\
                     zt.position.new(\n\
                         entry = close,\n\
                         stop = close - atr * 1.5,\n\
                         reward_risk = 2.0,\n\
                         x1 = bar_index,\n\
                         x2 = bar_index + 24,\n\
                         profit_color = #10b981,\n\
                         loss_color = #ef4444,\n\
                         show_ticks = false,\n\
                         show_cash = false,\n\
                         show_quantity = false\n\
                     )",
            ],
        ),
        (
            "editor",
            "Editor",
            &[
                "Ctrl+Enter (Cmd+Enter) kiểm tra và áp dụng script; Ctrl+F (Cmd+F) tìm chữ; \
                 Ctrl+W bật tắt xuống dòng, giống nút xuống dòng.",
                "Định dạng sắp lại script (khối thụt 4 dấu cách, dấu cách sau dấu phẩy, bỏ \
                 dấu cách thừa cuối dòng) rồi kiểm tra và áp dụng. Mở nạp file .pine hoặc \
                 .txt; Lưu ghi script ra file .pine.",
                "Tên hàm được gợi ý khi gõ, kèm tham số; dòng lỗi được gạch đỏ và bấm vào lỗi \
                 sẽ nhảy tới dòng đó.",
                "Một khối (if, for, hàm, lời gọi viết trên nhiều dòng) thu gọn bằng mũi tên \
                 sau số dòng. Ctrl+Shift+[ thu khối quanh con trỏ, Ctrl+Shift+] mở lại; thêm \
                 Alt thì thu hoặc mở mọi khối.",
                "Tên mà engine chưa có trong matrix, map, table, strategy, label, line, box, \
                 polyline hay request không làm script dừng: nó trả về na (không có giá trị) và một cảnh báo \
                 nêu tên đó một lần, ở dòng trạng thái và trên chart.",
                "Xuất PDF ghi toàn bộ các trang này, theo ngôn ngữ app đang dùng, vào một file \
                 để bạn đưa cho AI khác viết script mà engine này chạy được.",
            ],
        ),
    ],
    groups: &[
        ("keywords", "Từ khoá và kiểu", ""),
        ("series", "Chuỗi có sẵn", "Giá và vị trí của nến hiện tại."),
        ("casts", "Giá trị và chuyển kiểu", ""),
        ("ta_averages", "Đường trung bình và xu hướng", ""),
        ("ta_oscillators", "Dao động", ""),
        ("ta_bands", "Biến động và dải", ""),
        ("ta_signals", "Tín hiệu và điều kiện", ""),
        ("ta_extremes", "Đỉnh, đáy và pivot", ""),
        ("ta_statistics", "Thống kê", ""),
        (
            "ta_volume",
            "Chuỗi khối lượng và biên độ",
            "Đọc như chuỗi, không cần tham số.",
        ),
        ("math", "math", ""),
        ("math_constants", "Hằng số", ""),
        ("str", "str", ""),
        ("color", "color", ""),
        ("color_constants", "Màu đặt sẵn", ""),
        ("array_make", "Tạo mảng", ""),
        ("array_edit", "Đọc và sửa mảng", ""),
        ("array_statistics", "Thống kê trên mảng", ""),
        ("matrix", "matrix", ""),
        ("matrix_maths", "Phép tính ma trận", ""),
        ("map", "map", ""),
        ("plots", "Hàm vẽ chuỗi", ""),
        ("plot_styles", "Kiểu plot và hline", ""),
        ("shapes", "Ký hiệu, vị trí, cỡ và định dạng", ""),
        ("line", "line", ""),
        ("label", "label", ""),
        ("box", "box", ""),
        ("other_drawings", "linefill, polyline và chart.point", ""),
        ("drawing_constants", "Hằng số của hình vẽ", ""),
        ("tables", "table", ""),
        ("positions", "Vị trí bảng", ""),
        ("inputs", "Hàm input", ""),
        ("requests", "request", ""),
        ("tickers", "ticker", ""),
        ("time", "Thời gian", ""),
        ("symbol", "Mã và khung thời gian", ""),
        ("bar_state", "Trạng thái nến, chart và tuỳ chọn", ""),
        ("orders", "Lệnh", ""),
        (
            "trades",
            "Lệnh đã đóng và đang mở",
            "Mỗi hàm nhận số thứ tự của lệnh.",
        ),
        ("results", "Kết quả và tuỳ chọn", ""),
        ("alerts", "Cảnh báo, log và khai báo", ""),
        (
            "zt_position",
            "zt.position",
            "Phần mở rộng riêng của ZoneTrading (không chạy trên TradingView). Tham số bắt buộc: entry, stop. \
             Mặc định: x1=bar_index, x2=x1+20, xloc=xloc.bar_index, reward_risk=2.0, side tự suy, \
             profit_color=#089981, loss_color=#f23645, opacity=0.16, fill_style=\"gradient\", \
             stats_visibility=\"always\", stats_format=\"full\", axis_labels=\"off\", tick_size=syminfo.mintick.",
        ),
        ("zt_position_values", "Giá trị zt.position", "Mảng các zt.position đang hoạt động."),
    ],
};
