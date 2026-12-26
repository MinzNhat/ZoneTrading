# ZoneTrading EA

MQL5 sources of the expert advisor the connector installs in the user's MT5. It receives orders
from the connector and sends them with `OrderSendAsync`, so several orders do not wait for each
other. It never decides to trade by itself.

Migration: from `frontend/core/BE/fast_trade`. Only `.mq5` sources live here; the compiled
`.ex5` is built by MetaEditor during packaging and is not committed.
