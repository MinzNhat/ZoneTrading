# Changelog

All notable changes are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.3.1] - 2027-01-02

### Fixed
- Side candles (the symbol card's daily candles, a study's other interval, Zoni's analysis): a symbol with a shorter history than was asked for is no longer asked again on every refresh of the right panel, and a failed ask waits 30 seconds before the next one instead of repeating at once.
- Self-hosted server: the visitor address Cloudflare passes on is believed only from the tunnel on the same machine, so with LAN access on nobody can pass the per-address sign-in and MCP limits by writing a made-up address.
- Self-hosted server: a flood of failed sign-ins from many addresses no longer wipes the count of an account being locked out; only finished windows and the keys with the fewest failures make room.
- Stickers keep at most 16 code points of their picture, so a drawing edited by hand cannot lay out a whole text at icon size.

## [1.3.0] - 2027-01-02

### Added
- Several charts: a button at the right end of a chart's header (or the Z key) enlarges it over the others, growing from its place with the other charts dimmed around it; Z again, the button, or a press outside gives the room back.
- Several charts: "Link time" keeps their time axes in step; the whole row in the layout menu turns it on or off.
- Go to date, and an automatic price scale item, in the chart's menu.
- Drawing tool "Icon": one button on the toolbar opens a picker of emoji by group, like TradingView. A placed icon has four corners to scale it and a knob to rotate it; the last one chosen is kept for the next.
- The crosshair legend shows the values of the indicators on the chart.
- The window opens where and at the size it was closed.
- Watchlist: opens by default for guests; a card under the list shows the symbol, where it comes from, the price, the day's change and how it did over 1W, 1M, 3M, 6M, YTD and 1Y. The market filter is an icon at the end of the search.
- MCP: `zoom_chart` enlarges one chart of several (or gives the room back) so an agent can work on it alone; `get_state` tells which chart is enlarged. Changing a timeframe now opens that chart's own timeframe menu, or presses its toolbar button, instead of only pressing the chart.
- Zoni: "Skip animations", an on/off button beside the chat input: Zoni's changes, from an API key or an MCP agent, happen at once, without its pointer. Only the person changes it; an MCP agent reads it in `get_state`.

### Changed
- The DOM opens scrolled to where the asks meet the bids; your own scrolling is left alone after.
- Zoni's send button is a round arrow.
- Wheel zoom on the price axis eases less, so it no longer floats up and down.
- The chosen drawing tool's corner arrow takes the accent colour too.

### Fixed
- Zoni settings: the lit tab and the page under it could disagree (Key lit, MCP page shown).

## [1.2.1] - 2027-01-02

### Fixed
- News: headlines and summaries showed raw HTML codes such as `&#x2018;went too far&#x2019;`. Every numeric entity (decimal and hex) is now decoded, and text a feed encoded twice is decoded again.
- News: MarketWatch items were up to a year and a half old, because its real-time headlines feed stopped updating in 2025. The app reads its top stories feed, which is kept current, and leaves out any item older than two weeks, so a feed that goes quiet no longer fills the page with old news.
- Economic calendar: the week's feed starts on its Sunday, so the list opened on days already gone. It now opens on today's first event (or on the latest ones, when today has none).

## [1.2.0] - 2027-01-02

### Fixed
- Orders reach the MT5 terminal sooner: the host's price reads take the terminal at the front of its queue, and an order took it at the normal place behind them, waiting behind up to eight reads (or a quarter of a second) before it was sent. It now queues at the front too, in the order it came.
- Watchlist: the Binance rows on screen get their bid and ask pushed by Binance over one socket per market, as they change, instead of two symbols asked each second (twelve rows took six seconds to fill, and each then changed only every six seconds). It goes straight to Binance, never through the host.
- Watchlist: rows scrolled into view never got a price; only the first twelve rows of the list ever did. The table took every row for shown (inside the scrolling view it cannot tell while drawing), so the rows on screen are now measured against the view, and a scroll asks for the new rows at once.
- Watchlist: the rows of your own MT5 (through the connector) had no bid or ask unless the chart showed that symbol: nobody asked for them. A host that relays the connector's socket (Cloud) now has them pushed every 5 seconds, so a list costs it little; a host without that socket (self-hosted) reads them as it reads its own prices. Needs the connector of this version; an older one simply pushes none, as before.

### Changed
- Long menus (indicators, drawing tools, templates and the other lists of menus) draw only the rows on screen, so a long one opens and scrolls without drawing the rest, and on a touch screen a flick glides on and slows down, as the watchlist and settings lists already did.
- The watchlist works its symbols out again only when the list, the search, the market, the favourites or the recent symbols change, not on every price tick, and looks each symbol up at once instead of walking the whole list.
- Whether the news is wanted is read from its one setting on each price tick, not from a whole chart look.

## [1.1.2027] - 2027-01-01

### Fixed
- Sharp text everywhere (the app, the Web, Admin) at fractional display scales such as 125%: each letter is now stretched by a fraction so the tops of lowercase letters and capitals land on whole pixels, the light hinting the system and browsers give their own text. Before, at 11 px text on a 125% screen the flat tops fell half way across a pixel row and every line looked soft. At 100% and on phones nothing visible changes.
- Sharp icons: every icon is placed on whole screen pixels after the shifts of the views it sits in. Inside some views at 125% they sat half a pixel low, so every level line of every icon (navbar, menus, drawing tools, bottom tabs) spread over two rows.
- Web: moves of the mouse and fingers reach the app at the start of the next display frame, so that frame draws them, and several moves in one frame are taken together: a fast drag of the chart or an axis no longer misses a frame when a move lands just after one was drawn.
- Web: a single notch of the mouse wheel zooms the chart as smoothly as the app. Each part of the notch now reaches the app at the start of the display frame that draws it, where before the chart drew only every other frame while a notch glided; the chart also zooms as soon as a part arrives instead of one frame later.
- Even borders on desktop screens at 125%: every panel, button, field and tab now sits on whole device pixels and its lines are a whole number of them, where a box at a fractional place spread an edge over two faint rows, so one edge looked thin and crisp and the next thick and soft. Phones and other dense screens (2x and more) are drawn as before.
- Icons in the light theme on desktop screens match their text: their lines are a little heavier (dark lines read thinner on a light ground than light lines on a dark one), curves and slanted lines are no longer drawn wider than straight lines, and the faintest edge pixels, which read as blur, are dropped. A large icon (at a larger interface size) gets lines of the nearest whole width instead of always the thinner one. The dark theme and phones are unchanged.
- Dark text on a light ground is crisper on desktop screens: the soft edges of its letters get the contrast boost system text has, and semibold text also drops its faint outer fringe. Light text and phones are unchanged.
- The Appearance panel stays inside the window and scrolls, where its end was cut off on a low window or at a larger interface size.

### Added
- Interface size, in Settings > Appearance: Auto, 100%, 110%, 125% or 150%, kept on the device. Auto draws the app at 125% on a screen Windows leaves at 100%, the size most people know, and changes nothing on scaled screens, phones and tablets. Zoni can set it too (`set_interface_size`, through the app or an MCP link), moving its pointer to the same buttons.
- Reset sits beside the Appearance title, always in sight, where it used to be the last row under the colour grid.
- The price axis and the time axis keep stretching for a short moment when let go while moving, a shorter and slower glide than the chart's after a throw, and a chart whose prices were set by hand also glides up and down.
- The symbol search list (Ctrl+K) glides on after a flick on a touch screen, as the news list does, where it used to stop dead as the finger lifted.
- Web on phones: the page draws at most 2 device pixels a point, where a 3x screen (recent iPhones) filled 2.25 times the pixels for text that reads the same: animations and dragging the chart no longer stutter and the phone stays cooler. `?maxdpr=3` in the address draws at the full density again; `?maxdpr=` also sets a limit on any device.

## [1.0.25] - 2027-01-01

### Fixed
- Lots: each symbol remembers the volume it was last set or traded with, as MT5 mobile does, and a symbol not used yet starts from the latest. Opening the order panel no longer puts the volume back to 0.01, and the order panel and the quick Buy/Sell bar always show the same number: a change in either reaches the other.
- Drawing tools menu on a phone: it took up to five seconds to open the first time, because every icon was worked out pixel by pixel against every line of it. Each line now only touches the pixels around it; the icons are the same to the pixel and the menu opens in about a tenth of the time.
- Chart on a touch screen: a flick glides on for longer, with its speed taken from when each move was made rather than when the app got to it, and while a finger pans or the chart glides the price scale eases to the new bars instead of jumping.
- Chart dragged with the mouse, on the desktop and the Web: a quick throw glides on for a short way, as on TradingView, while a careful drag still stops where it is let go, and the price scale eases to the new bars during the drag instead of jumping.
- Web: the quick Buy/Sell bar's lot field was empty. The fonts arrive after the lots are first set, and the field kept a layout of no height while the number stayed the same; it now lays its text out again.
- Binance charts: the order book's changes come only while a liquidity heatmap shows the symbol, so a phone no longer reads one or two books a second it does not use.
- Pine on the Windows app: a script that trips an internal error stops alone and shows a problem, instead of stopping the background thread that runs every script. If that thread is ever gone, the chart notices and starts a new one, where Pine indicators used to stay frozen until the app was reopened.
- Admin tray: reading its labels no longer fails when another thread stopped while it held them.

### Changed
- The bottom panel's bulk button reads "Bulk close" ("Đóng hàng loạt"), or "Bulk cancel" ("Huỷ hàng loạt") on the orders tab, with a list icon and an arrow, so it says that it acts on many and that a choice comes first.

## [1.0.24] - 2027-01-01

### Fixed
- Notifications: a notice over a panel, such as the position sheet, is no longer crossed by that panel's buttons and texts.
- Web: the chart page stayed black after the loading screen in 1.0.23. The low-latency canvas request (`desynchronized`) made the browser show nothing of the WebGL canvas, so it is taken out again with its SDK patch `makepad-web-low-latency-canvas.patch`.
- Fibonacci extension: while its first two points are placed they show their round knobs again (1.0.23 drew only the trend line).
- `Cargo.lock`: the third-party `zmij` crate stays at the version it was locked to.
- Position sheet: the stop loss, take profit, partial target and break-even it suggests start from the current price, not from the entry, and the lots to close never exceed what is left open after a partial close.
- News on a phone or tablet: dragging the story list or the economic calendar scrolls it, with a short glide after a flick, and no longer opens the story under the finger.

### Changed
- News: the stories read like a newspaper's front page. The page's name and today's date head it over a fine rule; the lead story sits beside a large picture, three stories follow in a row of picture cards, and the latest come under it with their pictures at the left. The big places go to recent stories that have a picture; a story without one takes the whole line instead of showing a stand-in. On a phone the lead's picture sits above it and the others keep a small picture at the right.
- News: one margin all round, the bar's own padding: the cards keep the same room at the sides, at the bottom and between them, and line up under the bar's controls and their menus. On a phone the bar's two rows keep the same room above, between and below them, and the story counts sit level with the search field.
- Tabs: the chosen ground slides from the old tab to the new one (new `ZtSlideTabs`), for the page buttons of the navbar and the tabs of the bottom and right panels; other buttons ease into and out of their chosen look instead of jumping.
- Bottom panel on a phone: a tab showing only its icon is square. The replay bar takes two tidy rows, playing controls then where to start, each with its last buttons at the right end, instead of wrapping its controls anywhere. The line under the tab row is one pixel thick again over the account figures and the replay bar.
- Bottom panel: the tab row keeps as much room under its tabs as above them. The close-all button is now "Manage positions" ("Manage orders" on the orders tab, "Manage" on a phone) with a sliders icon, in a quiet grey instead of red and without an arrow, since it opens choices rather than closing anything at once.
- News: each market in the list has its own picture (breaking, crypto, macro, US stocks, Vietnam).
- Price label on a phone: unless a place was chosen in the settings, the countdown sits under the price, and closer to it. A computer keeps it beside the price.
- Position sheet on a phone: its buttons take two rows (stop loss, take profit, break-even; then partial close and break-even now), so no label is cut.

## [1.0.23] - 2027-01-01

### Fixed
- Web: the chart's `+` pointer is sharp on high-density screens: the browser gets the same picture at two pixels per point as well (an image set), with a plain picture as the fallback.
- Web: drawings under the mouse trail it less: the WebGL canvas asks for low-latency presentation where the browser offers it (new SDK patch `makepad-web-low-latency-canvas.patch`). This left the web chart black and was withdrawn in 1.0.24.
- Web: the wheel zoom no longer lurches: the browser already glides each notch, so the chart applies each part whole instead of gliding it a second time. The Windows app keeps its own glide.
- Fibonacci extension: while the second point is being placed only the trend line shows; the levels and their prices wait for the third point.
- Footprint window view: on a small chart or a phone the net delta row sits at the bottom of the table again instead of far below it.
- News on a phone: the wide search field is hidden in the narrow layout, as it was meant to be, leaving the row to the menus and buttons.
- Drawing toolbar: the small arrow on buttons that open a list sits closer to the corner.
- The right panel slides in and out and the charts give way to it smoothly, as they do for the bottom panel.

## [1.0.22] - 2027-01-01

### Fixed
- Web: the chart's `+` pointer is drawn by the browser's own cursor, in the colour and size set in the chart settings, so it no longer trails or jumps behind the mouse, over the chart, its panes or the drawing toolbar (new SDK patch `makepad-web-system-crosshair.patch`). The Windows app still paints it itself.
- Web: a text cut with an ellipsis is measured a few times and remembered instead of letter by letter on every frame, so the News page, the economic calendar and other long lists scroll without stutter.
- Phones and tablets, in the browser too: holding a finger still on the chart shows the crosshair with its price and time, and moving the finger moves it.
- Footprint: a chart read again (a new interval, a connector back online) asks again for the footprints it was waiting for instead of leaving those candles empty; a busy or slow source is asked again after five seconds without using up a retry; a connector's MT5 footprints go two at a time.
- Connector: footprint and replay-tick reads, which MT5 may take seconds to answer far back, have places of their own, and the prices and sign of life sent to the apps never wait behind any read, so a deep footprint load no longer drops the connector's link.
- The first point of a new drawing no longer shows a dot under the pointer; the crosshair, and the loupe on small screens, show where it goes.
- A Fibonacci extension shows its levels only once the third point is being placed; while the second is placed only its trend line shows.
- The info line's numbers sit together on one card.
- While the Liquidity Heatmap's order-book column is resized, the crosshair follows the pointer.
- Opening the chart from the landing page's launch no longer shows a second loading picture: the app downloads during the launch and the screen stays on its dark candle until the chart shows.

### Changed
- A divider separates the Indicators button from the drawing tools button in the chart bar (not on phones).

## [1.0.21] - 2027-01-01

### Fixed
- Web: a mouse wheel notch now glides over a few frames, as browsers scroll pages, instead of jumping at once. Lists, the News page, the economic calendar and chart zoom scroll smoothly in the browser as they do in the Windows app (new SDK patch `makepad-web-smooth-wheel.patch`).
- Zoni: after drawing, its cursor carries on from where the drawing cursor stopped instead of jumping to the middle of the chart.
- AI tools (MCP): `position_status` fetches one-minute candles again when the cached ones do not reach back to a plan's start, and says in `note` when a plan had to be judged on the chart's timeframe; an `alertMessage` longer than 200 characters is refused with the limit instead of being cut quietly.
- The MCP connection steps use a plain hyphen instead of a long dash.

## [1.0.20] - 2027-01-01

### Fixed
- The web and tablet apps no longer redraw 60 times a second while idle: a button set to the state it already had asked for a new frame, and several do that on every event. Idle web frames fall from about 57 to 1 a second and the Windows app's idle CPU from about 16% to 2%.
- The reload button in the Windows title bar now has the shape and spacing of the window buttons beside it.
- The symbol search footer's left padding and the Pine editor footer's right padding match their top and bottom.

### Changed
- Live ticks redraw the chart at most 20 times a second.
- A touch flick keeps the chart gliding and slows down smoothly; the mouse wheel zooms smoothly, and the price scale glides to its new range during the zoom instead of jumping.
- The corner arrow on the drawing toolbar's dropdown buttons is less rounded.

## [1.0.19] - 2027-01-01

### Added
- Economic calendar: a "Keep holidays" chip beside the impact chips shows every Bank Holiday whatever currencies are picked.
- Economic calendar: the currency menu marks the picked currencies with a check.

### Changed
- News route uses the market map's spacing (6 px, 4 px when narrow), between the cards too.
- The calendar header's count, month and filter buttons are evenly spaced; the filter's Reset button sits beside the currency menu.
- The drawings toolbar's corner arrows are rounded to follow the button's corners.
- Zoni grabs a position's stop at its real handle before pulling it, and walks the pointer on from where it let go instead of jumping.
- Zoni clears many drawings faster: one marquee per tight group, quicker hops between groups, and a single trip to the bin at the end.
- Workspace deletes wait in line behind saves and retry once after a revision clash, so deleting no longer fails while edits are still being saved.

### Fixed
- MCP `delete_workspace` always said the workspace was still being saved.
- MCP `get_chart_context` judged a position's outcome on the chart's timeframe; it now uses 1-minute candles and reports `judged_on`.
- MCP `update_drawing` with `alert: false` did not turn the alert off.
- MCP accepted `alert` on drawings that cannot alert and non-true/false values; both are now refused.
- MCP `get_chart_context` now reads back `alertMessage`.
- MCP source `binance` quietly opened Binance Futures; it now fails and names the right source.
- MCP rays and extended lines stopped 15 bars after the last candle unless told otherwise; they now run on.
- MCP `get_candles` with a negative or tiny `before` returned nothing; it is now refused.

## [1.0.18] - 2027-01-01

### Added
- News route: an economic calendar month view (button in the calendar's header): a wall-calendar grid with a dot per event by impact; pick a day to list only its events; arrows move between months.
- News route: the calendar's filter button now sits in the calendar's own header, and its filter row opens inside the calendar card.

### Changed
- News route reads like a newspaper page: a lead story with a large picture and headline, then stories split by hairlines with a time column, a kicker line, two-line headlines and a small picture on the right.
- Workspace tabs share one curved foot with their neighbour; a hovered tab shows whole over plain tabs but stays under the selected tab.
- Zoni drags a position's target and stop straight up or down from the box's middle, lets go of the target and moves to the stop before pulling it.
- Zoni's chat shrinks into the round Zoni when it folds and grows out of it when it opens; a closed chat comes back as the round Zoni while Zoni works.

### Fixed
- The calendar filter button did nothing.
- The news route's calendar stayed empty when it arrived after the page had opened.
- Zoni's chat did not reopen after an MCP chat's reply when the chat went on waiting for the next message.
- MCP `delete_workspace` said "Done" while the workspace was still being saved and stayed; it now says what happened.
- MCP `draw` refused `alert` and `alertMessage` on levels and trendlines.
- MCP `position_status` was always empty for saved Position plans.
- MCP `screenshot_chart` no longer shows Zoni's chat or pointers.
- MCP reads with a chart number that is not open now fail instead of reading another chart.
- MCP `get_candles` reports timeframes the source does not have within seconds instead of waiting 30 s.
- MCP `get_calendar` refuses an unknown `min_impact`; its description says the feed has no actual figures.
- Rays and extended lines drawn by Zoni are read back as ray and extended, not trendline.

## [1.0.17] - 2027-01-01

### Added
- MCP `screenshot_chart`: a PNG of one chart (plot, price and time axes) exactly as it is on screen, never other panels. Desktop and Android; the web build answers that it cannot take one.
- News route: economic calendar search and a filter row you can open and close (impact, currencies, reset, shown/total count).
- News route: pictures for news cards from the feed itself (https only); cards without one show the source's initials instead of a third-party logo.

### Changed
- News cards and calendar rows are drawn only while visible, so long lists scroll smoothly.
- A hovered workspace tab shows the same curved frame as the selected tab.
- An economic calendar that could not be loaded is asked again after 20 s instead of 10 minutes, so it no longer stays empty for a while.
- Zoni's cursor loads older candles before drawing at a time not yet loaded, and pans again if the drawing is still off screen, so marks no longer jump to the chart's left edge.

## [1.0.16] - 2026-12-31

### Added
- MCP `get_calendar`: this week's economic calendar the app already loaded, filtered by currency and impact.
- MCP `get_order_flow`: buy/sell volume, delta, cumulative delta and point of control per bar from the footprints already loaded (MT5 only).
- MCP drawing groups: `draw` takes a `group` name, `get_chart_context` shows it, and `delete_drawings` removes a whole group.
- MCP price alerts: a `level` or `trendline` drawn with `alert: true` (and `alertMessage`) notifies the person when price crosses it; it never places an order.
- `get_chart_context` reports each Position plan's status (`pending`, `filled`, `tp`, `sl`).
- `get_market_structure` reports how much of each FVG and order block is filled (`filled_pct`, remaining range), how many times price came back (`touches`, `last_touch`), and counts the forming bar.

### Fixed
- MCP calls made while the app reconnects wait up to 20 seconds for it instead of failing at once.
- `get_state` and `get_chart_context` give the same symbol and source for a chart.

## [1.0.15] - 2026-12-31

### Fixed
- **Zoni MCP reads fresh candles**: `get_candles` and `get_market_structure` no longer answer from stored candles that stopped updating for a timeframe the chart does not show; candles whose newest bar is more than one bar behind the clock are reloaded first.
- **`last_closed` is judged by the clock**: the newest bar counts as closed only once its time has passed, and every frame now reports `stale` and `as_of`.

## [1.0.14] - 2026-12-31

### Added
- **Multi-target Partial TP (`TP1`, `TP2`, up to 4 levels) & Break-Even (`BE`) levels on Long/Short Position drawings**: Each level supports an enabled toggle, draggable chart handle, `% vol` allocation (for Partial TPs), line color, line width (default `0.5px`), line style (default `solid`), label text, text color, font size (default `7px`), horizontal text position (`left` / `center` / `right`), automatic candle hit-check (`✓`), and strict box-width truncation so labels never overflow narrow boxes.
- **Expanded Position Settings & Limit/Stop Order Handoff**: Added a dedicated `Levels` tab (with `+ Add level` and delete buttons), exposed `Target line` / `Stop line` styling and `Text` options (`textColor`, `textPosition`, level label toggles) in EN + VI, and upgraded the Position `Limit / Đặt lệnh` button to auto-populate Partial TP rows on the Order Ticket according to each target's configured `% vol`.
- **Full MCP & Zoni Live Animation for Position Levels**: Extended MCP `draw` and `update_drawing` for `position` items with `targets` / `partial_tps`, `be_target`, `profitColor`, `lossColor`, `textColor`, `textPosition`, and per-level styling/font size (`7px` default), animated smoothly by Zoni's `DragLevels` cursor phase (`DragBody -> DragTp -> DragSl -> DragLevels`).

### Fixed
- **Guest Demo (Paper) Trading on Self-Hosted Core**: Automatically enable local `DevicePaper` for guest sessions (`owner.is_empty()`) so guests can place demo orders out of the box even when signed-in users trade through Core.
- **Standardized 8px Default Text Size**: Set default drawing text size to `8px` across drawing tools, quick settings bar, and MCP (with `7px` specifically for Position BE/TP level lines), while preserving any previously saved per-tool user styles.

## [1.0.13] - 2026-12-30

### Fixed
- **Signed Android APK bundled in release**: Rebuilt and signed `ZoneTrading.apk` with all `v1.0.9`–`v1.0.12` fixes (tablet keyboard strip, Zoni virtual keyboard suppression, drawing tools cleanup, Modify dialog Partial TP, 10 MCP upgrades) so Android devices detect and install the APK update cleanly.

## [1.0.12] - 2026-12-30

### Improved
- **Modify dialog Partial TP (Limit, Stop & Positions)**: Added full Partial TP rows (`+ Add target` / remove) directly to the Modify order/position dialog so users can add, edit, or clear partial TPs for Limit orders, Stop orders, and open Positions from both the Orders/Positions table and the chart.
- **MCP `get_candles` reliability & pure JSON**: Reuse prefetched `MarketController::cached_candles` and bare-symbol matching, raise background multi-TF fetch timeout from 10s to 30s, and always return pure JSON with structured `errors` (never prose prefixed before JSON).
- **MCP `draw` HTF past & future anchors**: Allow historical HTF timestamps before currently loaded LTF candles (drawings are shared by symbol across all timeframes), and allow flexible future projection horizons (up to 45 days for Elliott waves, path, fib/gann/channels, rays; 120 bars / 7 days for standard tools; still strictly capped by Replay cursor).
- **MCP `get_market_structure` multi-timeframe**: Support `timeframes: ["1d","4h","1h"]` array to fetch and compute swings/BOS/OB/FVG across multiple timeframes in a single call.
- **MCP `get_chart_context` & `get_state` enrichment**: Embed `theme`, `candle_up_color`, `candle_down_color`, `bare_symbol`, and `source` directly in `get_chart_context` (and `bare_symbol` + `source` in `get_state`).
- **MCP `wait_for_message` & `send_message` ergonomics**: Return structured JSON `{status, text, image_count}` from `wait_for_message` with optional `timeout_seconds` (default 75s, max 110s); return clear `{"error": "app_disconnected", "delivered": false}` from Core MCP when the app disconnects (and graceful `{"status": "ended"}` for `end_session`).
- **Standardized timeframe docs**: Use standard timeframe names (`15m`, `1h`, `4h`, `1d`) consistently across MCP instructions and tool schemas.

## [1.0.11] - 2026-12-30

### Fixed
- **Duplicate striped candles after rollover**: Lock `BrokerClock` to `"ny-close"` for known NY-close brokers and ignore frozen ticks (`stamp <= _last_stamp`) during market breaks so timestamps never drift every 15 minutes; update `Chart::refresh_candles` to replace the tail from `newer.first().time` onward so timestamp corrections self-heal.
- **Tablet bottom black strip on input focus**: Set `keyboard_resize: false` on the root window body so focused inputs pan above the keyboard without shrinking the entire layout and leaving an empty black band at the bottom.
- **Zoni AI popping up user virtual keyboard**: Open inline drawing words, symbol search, tab rename, Pine editor, and drawing bar inputs silently without taking OS keyboard/IME focus during Zoni automation, and dismiss active IME when a Zoni run starts.
- **Drawing tools unresponsive after Zoni actions**: Close all `DrawingBar` popovers, `DrawingRail` popups, and inline editors and reset `hand.tool` when `DrawMotion` finishes, aborts, or `end_ai_run` runs.
- **Limit & Stop order Partial TP**: Clamp initial `+ Partial` draft price strictly before any final TP, calculate remaining unallocated lots for multiple partial TPs, preserve pending order partial TP lots on chart drag, use float-epsilon matching for pending order target edits, and reuse `found_in_orders` in `LiveTrading.execute`.

## [1.0.10] - 2026-12-30

### Fixed
- **Connector sign-in lockout**: Automatically prune orphaned computer (`pc`) records with no linked MT5 accounts when reaching `MAX_COMPUTERS`, so users never hit *"Connection limit reached. Remove an old connection in Accounts & MT5 first."* while Accounts & MT5 is empty.

## [1.0.9] - 2026-12-29

### Fixed

- **Self-Hosted Web Infinite Reload Loop**: fixed `leave_for_landing` redirecting `/` to `/` forever when `guestAccess` is disabled on self-hosted OSS Web (where the app itself is mounted at `/`, with no separate landing page).
- **Market Map Core Transport & URL**: switched `MarketMapPage` from raw `Transport` + `auth.server_address()` to `CoreClient::get_market` / `CoreClient::get_outside`, eliminating malformed `"[io] ..."` URLs after tunnel reconnects and automatically retrying when a fresh Bearer token arrives.

## [1.0.8] - 2026-12-29

### Fixed

- **Market Map VN & US Stocks Authentication (`401`)**: attached the signed-in session's Bearer token to Core `/api/market/map/{vn,us}` requests (never to Binance) and switched Core market-map fetches to IPv4-preferred transport, resolving `401 Unauthorized` when guest access is disabled.
- **Connections Dialog MT5 Status**: lit up the `MetaTrader 5` pill under *Data sources of this server* as green **Ready** whenever the user's own MT5 Connector is connected.

### Changed

- **Cleanup & Tests**: removed unused `Page::Sources` dead code in `zt-admin`, removed leftover `Heatmap (Beta)` labels in MCP/docs, and added unit tests for `UsStockProvider` (`services/core/tests/market/test_us_provider.py`).

## [1.0.7] - 2026-12-29

### Fixed

- **Market Map VN & US Stocks Visibility on OSS**: switched Market Map source detection from lazy `connections.sources()` to `market.source_kinds()` so VN Stocks and US Stocks tabs appear immediately on startup in self-hosted OSS while staying hidden (Crypto-only) on the shared Cloudflare demo.
- **US Stocks Source Label in Symbol Search**: added `US_STOCK` (`us-stock`) source recognition in `zt-core` and `symbol_search` so Yahoo Finance US stocks display as `"US Stocks"` / `"Chứng khoán Mỹ"` (instead of falling back to `"MT5"`) and support `US:<TICKER>` search prefixing.

## [1.0.6] - 2026-12-29

### Added

- **Built-In Self-Hosted US & VN Stock Providers (`us-stock`, `vn-stock`)**: added `UsStockProvider` (read-only bar-only Yahoo Finance OHLCV + ticks on the user's self-hosted machine) and enabled both `vn-stock` and `us-stock` by default in self-hosted Core and Connector so Market Map tiles jump straight into their charts (`vn-stock:<CODE>` and `us-stock:<SYM>`).

### Changed

- **Capability-Driven Market Map**: Market Map shows VN Stocks and US Stocks tabs only when the host provides `vn-stock` / `us-stock` (keeping the shared Cloudflare demo Crypto-only), hides `"Click to open chart"` whenever a market is non-clickable, and displays `Mkt Cap` instead of `24h Vol` for US Stocks.
- **Cleaner Connector UI**: removed the redundant `Data sources` tab from ZoneTrading Connector now that built-in public providers are enabled by default.

### Fixed

- **Trade Level Default Placement & Draft Persistence**: calibrated initial BE target (`36px`), SL (`44px`), Partial TP (`44px`), and TP (`56px`) distances relative to entry so new draft lines always appear within immediate reach on screen, and prevented chart panning/scrolling from dismissing the bottom modify sheet while a draft level is active.

## [1.0.5] - 2026-12-29

### Fixed

- **Chart Settings Persistence Across Connector Updates**: canonicalized `conn-<id>:<symbol>` keys to `<symbol>` when storing and resolving per-symbol and per-timeframe chart settings (with backward-compatible fallback for active legacy entries), so per-timeframe `trade.showLevels` and symbol customizations survive Admin updates and connector reconnects.
- **Auto-Enable Trade Levels Respects Global Setting**: prevented active positions/orders from re-enabling `trade.showLevels` when the user has explicitly configured it at the General ("All charts") or Symbol level.
- **Market Map US Stocks Fallback & Non-Clickable Tiles**: added 3-tier keyless fallback (`query1.finance.yahoo.com` → `query2.finance.yahoo.com` → `quote.cnbc.com` top 200 S&P 500 leaders) and disabled chart navigation clicks on US Stocks tiles where OHLC chart feeds are not available.

## [1.0.4] - 2026-12-29

### Changed

- **Keyless Market Map Data Sources**: migrated VN Stocks and US Stocks treemap feeds to Core-backed public endpoints (`/api/market/map/vn` via SSI public exchange API and `/api/market/map/us` via Yahoo Finance public screener API) with 60-second server caching and zero API keys required.

## [1.0.3] - 2026-12-29

### Fixed

- **Share / Tunnel Keep-Running Toggle**: exposed the `"Keep tunnel running when the app exits"` (`share.keep_running` / `keepRunning`) switch in ZoneTrading Admin's Share tab so detached Quick Tunnels survive Admin restarts and updates.
- **Bundled `cloudflared.exe`**: bundled `cloudflared.exe` in the Windows Admin installer so Quick Tunnel sharing works out of the box.

## [1.0.2] - 2026-12-29

### Fixed

- **ZoneTrading Admin Auto-Updater**: removed the redundant `User-Agent` header in `Updates::ask` that Makepad's Windows `blocking_http` rejected as a reserved header, restoring automatic GitHub Release update checks on Windows.

## [1.0.1] - 2026-12-29

### Added

- **Partial TP for Pending Limit & Stop Orders**: enabled adding, editing, dragging, and clearing Partial TP levels on pending Limit and Stop orders across the chart quick-edit sheet, chart level drag controls, Live MT5 Core, Paper broker, and Replay mode.
- **Persistent Pending Partial TP Promotion**: persisted `targets` and `pending_targets` across Core restarts (`partial_targets.json`), validated pending levels against the order's entry price rather than current market Bid/Ask, guaranteed unfilled Limit/Stop partial TPs are never triggered or deleted if price touches a TP level before fill, and automatically promoted them to the filled position (both Hedging exact-ticket and Netting new-ticket fills) in both snapshot decoration and the background monitor loop.

### Fixed

- **Zoni / MCP Default Drawing Font Size**: lowered `DEFAULT_ZONI_FONT_SIZE` from `9px` to `7px` for cleaner AI-authored chart labels.

## [1.0.0] - 2026-12-29

First public open-source release of ZoneTrading (Windows, Web, Android via Windows host, and self-hosted Core + MT5 Connector).

### Added

- **Platform Support & Non-Tech Onboarding**: added Platform Support matrix (Windows, Web, Android APK via Windows host, Linux/macOS self-build), 3-step Non-Tech Quick Start guides in README and GitHub Release notes, and expanded MCP client configuration snippets in `docs/mcp.md`.

### Fixed

- **Admin & Connector Localization**: replaced the stub `Translator` in `zonetrading_core.desktop.host_api` with bundled `en.json` / `vi.json` dictionaries synced with `zt-admin`, eliminating raw keys such as `mt5.test.ok`, `mt5.error.*`, `mt5.algo.*`, `data.restore.*`, and `users.error.*` in desktop/connector notices. Added all missing `member.*` connector error translations and safe fallback handling.
- **Security Hardening**: added zip-bomb protection (entry cap, manifest cap, total uncompressed cap, and bounded stream reads) to `read_backup`, ASCII guards before byte slicing in external calendar/RSS date parsers, and trimmed constant-time (`hmac.compare_digest`) password comparison in `Mt5Service`.
- **Core Lifespan & Cleanup**: migrated FastAPI `@app.on_event` hooks in `live_trading` and `paper_monitor` into `create_app`'s `lifespan` context manager (0 deprecation warnings in pytest), unified Core's runtime `__version__` with `pyproject.toml`, and removed ~445 lines of dead right/bottom News panel code.

## [0.7.4]

### Added

- **Multi-Market News Terminal**: dedicated `News` route aggregating live Tree News, FinancialJuice, MarketWatch, and VnExpress feeds alongside an interactive Economic Calendar, plus smart pair-matched calendar markers directly on each chart.
- **GPU-Interpolated Liquidity Heatmap**: smooth 2D-texture bilinear GPU heatmap renderer with full Y-axis coverage, persistent depth across timeframe switches, and DOM rendered cleanly above candles with reset/TF margin.
- **Market Map (Treemap & Voronoi)**: dedicated Market Map route supporting Crypto Spot, Crypto Futures, US Stocks, and Vietnamese Stocks in both Treemap and Voronoi layouts with customizable color scales.
- **UI & Input Polish**: crisp high-contrast caret and selection highlight across all text inputs and inline drawing text editors (with arrow-key cursor navigation and `Ctrl+A`), one-click Copy button on Pine runtime error notices, and 4 new demo screenshots in README.

### Security

- Sanitized untrusted external news article URLs (`http://` / `https://` only), enforced strict HTTP/WebSocket origin checks and message size caps in Core, and pinned baseline security headers (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, `Permissions-Policy`, `Cross-Origin-Resource-Policy`).

## [0.6.9]

### Fixed

- **Connector MT5 Auto-Recovery**: saved workspace charts pointing to a restarted or updated Connector now automatically rebind to the online connector and reload candles/ticks (and clicking Retry refreshes online connectors too).
- **Bookmap-Style Liquidity Heatmap**: replaced overlapping red/green smudges with a crisp thermal palette (indigo -> cyan -> gold) distinct from Footprint text, non-overlapping time buckets, and a live right-edge resting-liquidity histogram with top Ask/Bid wall volume labels.

## [0.6.8]

### Added

- **Client-Direct Binance Footprint**: Spot and Futures symbols now offer Footprint charts directly from Binance's public `aggTrades` endpoint (zero server load, real buy/sell aggressor volume, Bid x Ask / Delta / POC / Imbalances / Hover Window).
- **Live In-App Binance Liquidity Heatmap**: rolling in-memory recorder polling real Binance 100-level order-book depth snapshots every 2s, rendered behind Footprint bars with 95th-percentile intensity scaling, Replay cursor cutoff, and a **Liquidity heatmap (live)** toggle in Chart Settings.
- **Drawing Handles & News UX**: added 4 single-axis edge midpoint handles to Rectangle / Ellipse / Triangle / Date-Price Range, added the 4th parallel corner handle to Parallel / Flat / Disjoint / Fib Channels, and added a **Filters** toggle button in the right panel's News tab.

### Fixed

- Fixed tablet-width layout oscillation when the right panel is open.
- Fixed AI chat input soft-wrapping on tablet and desktop.

## [0.6.7]

### Added

- **Zoni MCP Full Drawing & UI Animations**:
  - Full support for all rail drawing tools and 27 styling/settings fields (`lineStyle`, `width`, `textColor`, `fontSize`, `textAlign`, `textPosition`, `visibleTimeframes`, per-level `fibLevels` colors/styles/widths, `fibSettings`, `toolOptions`, `rectangleSettings`, `positionSettings`).
  - Animated `DrawingBar` popovers and **Drawing Settings** dialog interactions during `draw` and `update_drawing`, plus multi-wave **Ctrl + Marquee** selection and trash-button deletion for `delete_drawings`.
  - Updated MCP `SERVER_INSTRUCTIONS` with `0.5px` default stroke width, exact swing-pivot anchoring for BOS/CHoCH/MSS (`extend_bars: 0`, centered label), LTF + 1 level `visibleTimeframes`, and theme/candle-matched colors.
- **Self-Hosted Connector & Sources**:
  - Client-managed data sources (including VN Stocks) with auto-start on launch in ZoneTrading Connector.
  - Direct client-side Binance REST/WebSocket candles and order books (DOM).
- **Admin & Governance**:
  - Automatic update checks and in-place installer support in `zt-admin` from GitHub Releases.
  - Added `CLA.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, and hardened security checks across Core, Connector, and Admin.

### Fixed

- Smart auto-scroll in Zoni chat (follows new messages automatically, pauses immediately when scrolling up, resumes at the bottom or when sending).
- Fixed bottom-right toast notification close (`×`) button hit-testing.
- Fixed self-hosted MCP `/ws/ai` wire format (`call`, `answer`, `image_part`).
- Fixed MT5 live tick streaming and candle updates, Fibonacci circle/spiral/speed resistance anchor stability, cursor hover state reset, and watchlist/connector UI polish.

## [0.6.0]

### Added

- **Phase 9 (Server)**: moved `zonetrading_core` (`accounts`, `documents`, `market`, `trading`,
  `connector`, `mt5`, `assistant`, `app`, `desktop`) into `services/core` with `HostPolicy`
  (ADR 0002), self-hosted MCP (`/api/ai/link`, `/ws/ai`, `/mcp/{token}`), `hostData` toggle in
  `zt-admin`, and revisioned `/api/profile/paper` sync.
- **Phase 9i (Contracts)**: typed REST and WebSocket contracts in `zt-protocol` backed by
  shared fixtures in `crates/zt-protocol/fixtures/`, `features` capability advertisement in
  `/api/auth/config`, and `ZT_ADMIN_CORE` source-run support.
- **Phase 10 (Connector & EA)**: moved `zonetrading_connector` into `services/connector` with
  standalone `rules.py` parity checks, enforced `clean_server` URL validation, and moved
  `ZoneTradingFast.mq5` into `services/connector/ea/`.
- **Phase 11 (Packaging & Releases)**: added `packaging/windows/{server_entry.py,zonetrading_server.spec,admin.iss,app.iss,Vietnamese.isl,assets/}`,
  `packaging/build_release.py`, `.github/workflows/release.yml`, packaging & build-from-source
  docs, and first-run `lang.txt` detection in `zt-admin`.

### Migration history

- The layered workspace: `zt-core`, `zt-pine`, `zt-studies`, `zt-quant`, `zt-protocol`,
  `zt-application`, `zt-assistant`, `zt-ui`, `zt-app`, `zt-admin`, with the layer check.
- The self-host server and connector packages, and the personal hosting policy.
- Makepad SDK setup at a pinned revision with ZoneTrading's 29 patches.
- Phase 1 pure domain moved into `zt-core`: `time`, `market` (`types`, `connector_ids`,
  `symbols`, `symbol_match`, `connections`), `series`, `layout` (`arrangement`, `document`,
  `viewport`, `setting_rows`, `shortcuts`, `quick_ring`), `drawings`, `trading` (`orders`,
  `order_planning`, `trading_panels`, `replay_steps`, `replay_trading`, `device_paper`) with
  130 unit tests passing.
- Phase 2 Pine Script engine moved verbatim into `zt-pine` (lexer, parser, formatter,
  evaluator, TA/arrays/matrix/tables/drawings/strategy/broker libraries, catalog, examples,
  samples) with 77 unit tests passing (9 indicator-dependent tests deferred to Phase 3).
- Phase 3 indicators, market studies (`averages`, `settings`, `pine_tables`, `pine_view`,
  `studies/{bubbles,ict,series,structure,trendlines,watch}`) and `footprint` moved verbatim
  into `zt-studies` (26 unit tests passing), together with the 9 deferred Pine scene tests in
  `crates/zt-studies/tests/pine_scene.rs` (8 passed, 1 `#[ignore]`).
- `chart_settings` moved verbatim into `zt-application::chart_settings` alongside
  `services/core/zonetrading_core/chart_settings_fields.json` (5 unit tests passing).
- Phase 4 use cases, runtime, and PDF writer moved verbatim into `zt-application`:
  `runtime/`, `auth`, `candle_page`, `direct_feed` (re-exporting connector id helpers from
  `zt-core::market::connector_ids`), `drawings`, `sample_market`, `session` (`ShellSession`
  re-exported at crate root), `workspaces`, `pdf/`, and `examples/resource_probe.rs` (43 new
  unit tests; 48 total passing in `zt-application`).
- Phase 5 Zoni assistant moved verbatim into `zt-assistant`: `analysis`, `analysis_checks`,
  `analysis_tools`, `chat`, `tools`, `SYSTEM`, and root re-exports (26 unit tests passing;
  no dependency on `Broker` or order execution).
- Phase 6 design system moved verbatim into `zt-ui`: `tokens`, `components/` (25 modules and
  `loader_cells.bin`), keeping `makepad_widgets` re-exported (11 unit tests passing).
- Phase 6b batch 1: `zt-pine/src` grouped into `source/`, `run/`, `library/`, `output/`,
  `editor/` (`zt_pine::editor::{catalog, names, examples}`), and `tests/` with all 77 unit
  tests and 9 `zt-studies` scene tests unchanged.
- Phase 6b batch 2: split `zt-pine`'s two largest logic files into modules by concern —
  `run/eval/{mod,cell,statements,expressions,args}.rs` and
  `library/drawings/{mod,args,position/{mod,create,read,setters}}.rs` — with all 77 unit
  tests unchanged (`editor/catalog.rs` kept intact as static docs data).
- Phase 6b batch 3: reorganized `zt-studies/src` into `registry/`, `indicator/`, `averages`,
  `settings`, `pine/{view/{mod,plots,drawings},tables}`, and
  `market/{bubbles,footprint,ict/engine/{mod,time,levels,imbalances,scene},series,structure,trendlines,watch}`,
  with all 26 unit tests and 9 Pine scene integration tests unchanged.
- Phase 6b batch 4: reorganized `zt-core` — lifted `trading_panels` into
  `zt-application::panels` and `quick_ring`/`shortcuts` into `zt-application::preferences`
  (10 tests moved cleanly: `zt-core` 120, `zt-application` 58; total 178 preserved), moved
  `setting_rows` to `zt-core::setting_rows`, and split `drawings/board/` and
  `drawings/settings/` by concern (no file in `zt-core` exceeds 1,000 lines).
- Phase 7a: moved the full `ZoneTrading` app (`app/src`, `resources/`, `build.rs`, and
  `packaging/windows/windows_resource.rs`) verbatim into `crates/zt-app` (binary
  `zonetrading`), rewiring imports to the layered crates (`zt-core`, `zt-pine`, `zt-studies`,
  `zt-application`, `zt-assistant`, `zt-ui`) with all 34 unit tests passing and
  `target/release/zonetrading.exe` building cleanly.
