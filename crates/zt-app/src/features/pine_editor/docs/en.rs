//! The Pine docs in English.
use super::Texts;

pub const TEXTS: Texts = Texts {
    title: "Pine Script docs",
    search: "Search functions and values",
    export: "Export PDF",
    page: "Page",
    nothing: "Nothing matches the search.",
    generated: "What the ZoneTrading Pine engine runs. Function arguments follow TradingView's \
                Pine Script v6 reference; (…) means the usual arguments of that function.",
    functions: "Functions",
    values: "Values",
    format: "Format and run",
    wrap: "Wrap long lines",
    open: "Open a .pine file",
    save: "Save as a .pine file",
    docs: "Pine docs",
    guide: "Guide",
    tour: &[
        (
            "Hi, I'm Zoni!",
            "This is the Pine editor. Write or paste a script here and it runs on this chart. \
             Let me show you around.",
        ),
        (
            "The code",
            "Line numbers on the left, colours for Pine words, and names suggested as you type. \
             Ctrl+F finds text.",
        ),
        (
            "Format",
            "Pasted code with odd indents or AI leftovers? Format tidies it into Pine's style, \
             then checks and runs it.",
        ),
        (
            "Wrap lines",
            "Long lines fold at the edge so you can read them without scrolling sideways.",
        ),
        (
            "Open and save",
            "Load a .pine or .txt file from your device, or save this script to a .pine file.",
        ),
        (
            "Docs",
            "Everything this engine runs, by subject. Export PDF gives you all of it in one \
             file, handy for asking another AI to write scripts that work here.",
        ),
        (
            "What I found",
            "After a check, this line says the script compiled or where the problem is. A \
             click on the problem takes you to its line.",
        ),
        (
            "Apply",
            "Apply puts the script on the chart. Ctrl+Enter does the same from the code.",
        ),
        (
            "Need me again?",
            "Press the question mark any time to see this tour again. Happy coding!",
        ),
    ],
    tabs: &[
        (
            "overview",
            "Overview",
            &[
                "ZoneTrading runs Pine Script with its own engine, written from the public Pine \
                 v4–v6 manuals. Scripts run on this device, inside the app: they never run as \
                 web code and they cannot reach your account, broker, orders or files.",
                "Write //@version=6 on the first line. Scripts for v1–v4 are upgraded \
                 automatically (renamed functions, transp, when=) and the editor says what \
                 changed.",
                "Code pasted from chat pages and AI tools is repaired before it runs: Markdown \
                 code fences, curly quotes, escaped line breaks, && || and !, semicolons, \
                 /* */ comments, True/False/None/elif and two-space blocks. Format lays the \
                 whole script out in Pine's four-space style.",
                "A script runs once over the chart's history (up to the newest 20,000 bars), \
                 then only the forming bar is recalculated on each new price, as on \
                 TradingView: its changes are rolled back until the bar closes, except varip \
                 variables.",
                "Limits: 200,000 characters of source, 100,000 elements per array, the newest \
                 2,500 lines, labels and boxes each, and a time limit that stops runaway \
                 loops with the message \"The script takes too long\".",
                "Not available: importing published TradingView libraries, and fundamental \
                 data (request.financial, earnings, dividends, splits, economic, quandl, seed \
                 return na so the rest of the script still runs).",
            ],
        ),
        (
            "language",
            "Language",
            &[
                "Pine's statements and types: var and varip, := reassignment, if/else, switch \
                 with and without an expression, for … to … by, for … in over arrays and maps, \
                 while, break and continue, the ?: operator, tuples [a, b] = f(), the history \
                 operator x[1], user functions with =>, user types (type), enums and \
                 methods.",
                "Blocks are indented by four spaces. A line that goes on from the line before \
                 is indented by a number of spaces that is not a multiple of four.",
            ],
        ),
        (
            "ta",
            "Technical analysis",
            &[
                "The ta namespace: moving averages, oscillators, bands, signals and statistics \
                 over a series. Each call keeps its own history, so calling a ta function \
                 inside if or a loop works on the bars where it is reached, as on \
                 TradingView.",
            ],
        ),
        (
            "math",
            "Math, text & colour",
            &[
                "math works on numbers and on series. str builds and reads text: str.format \
                 understands {0}, {0,number,#.##} and similar patterns, str.format_time takes \
                 a time zone, str.match uses regular expressions. Colours are written #RRGGBB \
                 or #RRGGBBAA, or with color.new and color.rgb.",
            ],
        ),
        (
            "collections",
            "Arrays, matrices & maps",
            &[
                "array<T>, matrix<T> and map<K, V> of any type, including drawings and user \
                 types. Methods can be called on the object itself: a.push(x), m.get(0, 0), \
                 mp.put(k, v).",
            ],
        ),
        (
            "plots",
            "Plots",
            &[
                "plot draws a series as a line, steps, area, histogram, columns, circles or \
                 crosses; fill fills between two plots or two hlines; bgcolor and barcolor \
                 colour the chart; plotshape, plotchar, plotarrow, plotcandle and plotbar draw \
                 marks and candles.",
                "An indicator with overlay=false gets its own pane under the chart. \
                 force_overlay=true on a plot or drawing draws it over the candles anyway.",
            ],
        ),
        (
            "drawings",
            "Drawings & tables",
            &[
                "line, label, box, linefill and polyline objects, placed by bar index or by \
                 time (xloc.bar_time) or with chart.point. Objects can be changed after they \
                 are made and are deleted when a script keeps more than the limit.",
                "Tables float over the chart at their position: cells take colours, text \
                 size, alignment and tooltips, and can be merged. A table can be collapsed to \
                 its header, dragged, and moved with the arrow keys under the pointer \
                 (Shift for bigger steps).",
            ],
        ),
        (
            "inputs",
            "Inputs",
            &[
                "Inputs appear in the indicator's settings, grouped by group and inline as in \
                 TradingView. Their values are saved with the chart and kept when the script \
                 is edited.",
            ],
        ),
        (
            "data",
            "Data & time",
            &[
                "request.security reads other symbols and timeframes from the app's data \
                 sources (lookahead and gaps as on TradingView), request.security_lower_tf \
                 returns arrays of lower-timeframe values and request.currency_rate converts \
                 currencies. In Replay a script only sees bars closed before the replay \
                 cursor.",
                "ticker.heikinashi is calculated from the candles; Renko, Kagi, line break and \
                 point & figure tickers read the regular candles.",
            ],
        ),
        (
            "strategy",
            "Strategy",
            &[
                "Strategies are simulated on the chart: entries and exits with market, limit \
                 and stop prices, pyramiding, partial exits, commission and \
                 initial capital, with arrows at the fills and the usual results. Nothing is \
                 ever sent to a broker.",
                "Risk limits work as on TradingView: strategy.risk.allow_entry_in, \
                 max_position_size, max_intraday_filled_orders, max_intraday_loss, \
                 max_drawdown and max_cons_loss_days. A limit that is reached closes every \
                 trade, cancels the waiting orders and keeps new ones out for the rest of the \
                 day (fills and day loss, counted in UTC days) or for good (drawdown and losing \
                 days).",
            ],
        ),
        (
            "alerts",
            "Alerts & runtime",
            &[
                "alert() messages appear as app notifications (and on Android as system \
                 notifications when they are turned on). alertcondition is accepted. log.* is accepted and ignored; \
                 runtime.error stops the script with its message.",
            ],
        ),
        (
            "zt_extensions",
            "ZoneTrading extensions",
            &[
                "ZoneTrading-only extension: scripts using zt.position will NOT run on TradingView. \
                 If you need a script that runs on TradingView, draw zones with box/line/label instead.",
                "zt.position draws read-only Position tools (profit/loss zones, entry/SL/TP lines, \
                 progress fill, and stats cards) identical to the manual Position tool. They are \
                 never saved to account drawings, object tree, or undo history. Cap the count with \
                 max_positions_count in indicator()/strategy() (default 50, max 500; oldest evicted).",
                "Defaults for zt.position.new(entry, stop, ...): entry & stop are required; \
                 target = entry ± reward_risk * |entry - stop| (reward_risk = 2.0, lock_reward_risk = false); \
                 side auto-inferred (stop < entry => \"long\", else \"short\"); \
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
                "Example:\n\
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
                "Ctrl+Enter (Cmd+Enter) checks and applies the script; Ctrl+F (Cmd+F) finds \
                 text; Ctrl+W switches line wrapping, as does the wrap button.",
                "Format lays the script out (four-space blocks, spaces after commas, no \
                 trailing spaces) and then checks and applies it. Open loads a .pine or .txt \
                 file; Save writes the script to a .pine file.",
                "Names are suggested while you type, with their arguments; the problem line \
                 is underlined in red and a click on the problem goes to it.",
                "A block (an if, a for, a function, a call spread over lines) folds with the \
                 arrow after its line number. Ctrl+Shift+[ folds the block around the caret \
                 and Ctrl+Shift+] opens it; with Alt as well they fold or open every block.",
                "A name the engine does not have inside matrix, map, table, strategy, label, \
                 line, box, polyline or request does not stop the script: it returns na (no value) \
                 and a warning names it once, in the status line and on the chart.",
                "Export PDF writes all these pages, in the app's current language, into one \
                 file you can give to another AI so it writes scripts this engine runs.",
            ],
        ),
    ],
    groups: &[
        ("keywords", "Keywords and types", ""),
        ("series", "Built-in series", "The current bar's prices and positions."),
        ("casts", "Values and conversions", ""),
        ("ta_averages", "Moving averages and trend", ""),
        ("ta_oscillators", "Oscillators", ""),
        ("ta_bands", "Volatility and bands", ""),
        ("ta_signals", "Signals and conditions", ""),
        ("ta_extremes", "Highs, lows and pivots", ""),
        ("ta_statistics", "Statistics", ""),
        ("ta_volume", "Volume and range series", "Read as series, without arguments."),
        ("math", "math", ""),
        ("math_constants", "Constants", ""),
        ("str", "str", ""),
        ("color", "color", ""),
        ("color_constants", "Named colours", ""),
        ("array_make", "Making arrays", ""),
        ("array_edit", "Reading and changing arrays", ""),
        ("array_statistics", "Array statistics", ""),
        ("matrix", "matrix", ""),
        ("matrix_maths", "Matrix maths", ""),
        ("map", "map", ""),
        ("plots", "Plot functions", ""),
        ("plot_styles", "Plot and hline styles", ""),
        ("shapes", "Shapes, places, sizes and formats", ""),
        ("line", "line", ""),
        ("label", "label", ""),
        ("box", "box", ""),
        ("other_drawings", "linefill, polyline and chart.point", ""),
        ("drawing_constants", "Drawing constants", ""),
        ("tables", "table", ""),
        ("positions", "Table positions", ""),
        ("inputs", "Input functions", ""),
        ("requests", "request", ""),
        ("tickers", "ticker", ""),
        ("time", "Time", ""),
        ("symbol", "Symbol and timeframe", ""),
        ("bar_state", "Bar state, chart and options", ""),
        ("orders", "Orders", ""),
        ("trades", "Closed and open trades", "Each takes the trade's number."),
        ("results", "Results and options", ""),
        ("alerts", "Alerts, logs and declarations", ""),
        (
            "zt_position",
            "zt.position",
            "ZoneTrading-only extension (not supported on TradingView). Required args: entry, stop. \
             Defaults: x1=bar_index, x2=x1+20, xloc=xloc.bar_index, reward_risk=2.0, side auto, \
             profit_color=#089981, loss_color=#f23645, opacity=0.16, fill_style=\"gradient\", \
             stats_visibility=\"always\", stats_format=\"full\", axis_labels=\"off\", tick_size=syminfo.mintick.",
        ),
        ("zt_position_values", "zt.position values", "Array of active zt.position handles."),
    ],
};
