"""ZoneTrading Connector.

Runs on the computer where the user's MT5 terminal runs and keeps one WebSocket open to their
ZoneTrading server. Orders and market data of that account go through it; the MT5 login never
leaves the computer. Orders go to the ZoneTrading EA inside MT5 first (asynchronous sends) and
fall back to the MetaTrader5 Python package when the EA is not there, telling the user that
orders may be slower.

Migration: from `frontend/core/connector` and the EA sources in `frontend/core/BE/fast_trade`.
"""
