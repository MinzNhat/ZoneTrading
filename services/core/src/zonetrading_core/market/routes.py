"""Source-neutral market data routes.

``/api/market/*`` resolves a symbol id through the registry. MT5 ids are bare,
so these routes return the same payloads as the legacy ``/api/mt5/*`` routes,
which stay mounted unchanged, plus a ``source`` field.

App-managed MT5 instance providers (``mt5-<id>``) are filtered per caller by
``zonetrading_core.accounts.access_control``: hidden from listings and refused with 403
``data_source_not_granted`` unless granted. Other sources are unaffected.
"""

from __future__ import annotations

import json
import logging
import time
import urllib.request
from collections.abc import Callable
from typing import Any

from fastapi import APIRouter, Depends, HTTPException, Query, Response

from zonetrading_core.accounts.access_control import (
    Principal,
    market_principal,
    require_data_source,
)
from zonetrading_core.market import broker_sources
from zonetrading_core.market.data.provider import MarketDataError, MarketDataProvider
from zonetrading_core.market.data.registry import MarketDataRegistry
from zonetrading_core.market.data.symbols import MT5_SOURCE

logger = logging.getLogger("MT5_Bridge")

_LOGO_CACHE: dict[str, bytes | None] = {}
_LOGO_CACHE_MAX = 512
_MAP_CACHE: dict[str, tuple[float, list[dict[str, Any]]]] = {}
_MAP_TTL_SECS = 60.0
_MAP_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
)


def _fetch_json_url(url: str, extra_headers: dict[str, str] | None = None) -> Any:
    if not url.startswith("https://"):
        raise ValueError("Market map URL must use HTTPS")
    from zonetrading_core.assistant.chart_assistant_transport import provider_urlopen

    headers = {"User-Agent": _MAP_UA, "Accept": "application/json"}
    if extra_headers:
        headers.update(extra_headers)
    req = urllib.request.Request(url, headers=headers)  # noqa: S310
    with provider_urlopen(req, 10) as resp:
        return json.loads(resp.read().decode("utf-8", "replace"))


def _load_vn_market_map() -> list[dict[str, Any]]:
    seen: set[str] = set()
    tiles: list[dict[str, Any]] = []
    headers = {
        "Origin": "https://iboard.ssi.com.vn",
        "Referer": "https://iboard.ssi.com.vn/",
    }
    for exch in ("hose", "hnx"):
        try:
            payload = _fetch_json_url(
                f"https://iboard-query.ssi.com.vn/stock/exchange/{exch}",
                headers,
            )
        except Exception as exc:
            logger.debug("SSI market map fetch failed for %s: %s", exch, exc)
            continue
        for row in payload.get("data") or []:
            code = str(row.get("stockSymbol") or "").strip().upper()
            if len(code) != 3 or not code.isalpha() or code in seen:
                continue
            price = float(row.get("matchedPrice") or row.get("refPrice") or 0.0)
            pct = float(row.get("priceChangePercent") or 0.0)
            traded = float(row.get("nmTotalTradedValue") or 0.0)
            if price <= 0.0 or traded <= 0.0:
                continue
            seen.add(code)
            tiles.append(
                {
                    "symbol_id": f"vn-stock:{code}",
                    "ticker": code,
                    "price": price,
                    "change_pct": pct,
                    "weight": traded,
                    "sector": "",
                }
            )
    tiles.sort(key=lambda item: item["weight"], reverse=True)
    return tiles[:200]


_US_FALLBACK_SYMBOLS: tuple[tuple[str, str], ...] = (
    # Technology (35)
    ("AAPL", "Technology"),
    ("MSFT", "Technology"),
    ("ORCL", "Technology"),
    ("CRM", "Technology"),
    ("ADBE", "Technology"),
    ("CSCO", "Technology"),
    ("ACN", "Technology"),
    ("IBM", "Technology"),
    ("INTU", "Technology"),
    ("NOW", "Technology"),
    ("PLTR", "Technology"),
    ("PANW", "Technology"),
    ("CRWD", "Technology"),
    ("ANET", "Technology"),
    ("SNPS", "Technology"),
    ("CDNS", "Technology"),
    ("ADSK", "Technology"),
    ("FTNT", "Technology"),
    ("WDAY", "Technology"),
    ("ROP", "Technology"),
    ("MSI", "Technology"),
    ("FICO", "Technology"),
    ("DELL", "Technology"),
    ("APH", "Technology"),
    ("TEL", "Technology"),
    ("GLW", "Technology"),
    ("IT", "Technology"),
    ("CTSH", "Technology"),
    ("HPQ", "Technology"),
    ("HPE", "Technology"),
    ("DDOG", "Technology"),
    ("NET", "Technology"),
    ("SNOW", "Technology"),
    ("TEAM", "Technology"),
    ("SHOP", "Technology"),
    # Semiconductors (18)
    ("NVDA", "Semiconductors"),
    ("AVGO", "Semiconductors"),
    ("TSM", "Semiconductors"),
    ("AMD", "Semiconductors"),
    ("QCOM", "Semiconductors"),
    ("TXN", "Semiconductors"),
    ("MU", "Semiconductors"),
    ("AMAT", "Semiconductors"),
    ("LRCX", "Semiconductors"),
    ("KLAC", "Semiconductors"),
    ("ADI", "Semiconductors"),
    ("INTC", "Semiconductors"),
    ("ASML", "Semiconductors"),
    ("ARM", "Semiconductors"),
    ("MRVL", "Semiconductors"),
    ("NXPI", "Semiconductors"),
    ("MPWR", "Semiconductors"),
    ("ON", "Semiconductors"),
    # Communication (14)
    ("GOOGL", "Communication"),
    ("META", "Communication"),
    ("NFLX", "Communication"),
    ("DIS", "Communication"),
    ("TMUS", "Communication"),
    ("VZ", "Communication"),
    ("T", "Communication"),
    ("CMCSA", "Communication"),
    ("SPOT", "Communication"),
    ("CHTR", "Communication"),
    ("EA", "Communication"),
    ("TTWO", "Communication"),
    ("WBD", "Communication"),
    ("LYV", "Communication"),
    # Consumer Discretionary (24)
    ("AMZN", "Consumer"),
    ("TSLA", "Consumer"),
    ("HD", "Consumer"),
    ("MCD", "Consumer"),
    ("BKNG", "Consumer"),
    ("TJX", "Consumer"),
    ("LOW", "Consumer"),
    ("UBER", "Consumer"),
    ("NKE", "Consumer"),
    ("SBUX", "Consumer"),
    ("CMG", "Consumer"),
    ("ABNB", "Consumer"),
    ("MAR", "Consumer"),
    ("HLT", "Consumer"),
    ("ORLY", "Consumer"),
    ("AZO", "Consumer"),
    ("ROST", "Consumer"),
    ("GM", "Consumer"),
    ("F", "Consumer"),
    ("DHI", "Consumer"),
    ("LEN", "Consumer"),
    ("RCL", "Consumer"),
    ("DASH", "Consumer"),
    ("MELI", "Consumer"),
    # Financials (28)
    ("JPM", "Financials"),
    ("V", "Financials"),
    ("MA", "Financials"),
    ("BAC", "Financials"),
    ("WFC", "Financials"),
    ("GS", "Financials"),
    ("MS", "Financials"),
    ("BLK", "Financials"),
    ("AXP", "Financials"),
    ("C", "Financials"),
    ("SCHW", "Financials"),
    ("SPGI", "Financials"),
    ("PGR", "Financials"),
    ("CB", "Financials"),
    ("MMC", "Financials"),
    ("ICE", "Financials"),
    ("CME", "Financials"),
    ("KKR", "Financials"),
    ("BX", "Financials"),
    ("APO", "Financials"),
    ("MCO", "Financials"),
    ("AON", "Financials"),
    ("USB", "Financials"),
    ("PNC", "Financials"),
    ("TFC", "Financials"),
    ("COF", "Financials"),
    ("PYPL", "Financials"),
    ("COIN", "Financials"),
    # Healthcare (24)
    ("LLY", "Healthcare"),
    ("UNH", "Healthcare"),
    ("JNJ", "Healthcare"),
    ("ABBV", "Healthcare"),
    ("MRK", "Healthcare"),
    ("TMO", "Healthcare"),
    ("ABT", "Healthcare"),
    ("ISRG", "Healthcare"),
    ("AMGN", "Healthcare"),
    ("DHR", "Healthcare"),
    ("PFE", "Healthcare"),
    ("BSX", "Healthcare"),
    ("SYK", "Healthcare"),
    ("VRTX", "Healthcare"),
    ("GILD", "Healthcare"),
    ("BMY", "Healthcare"),
    ("MDT", "Healthcare"),
    ("ELV", "Healthcare"),
    ("CI", "Healthcare"),
    ("REGN", "Healthcare"),
    ("ZTS", "Healthcare"),
    ("CVS", "Healthcare"),
    ("HCA", "Healthcare"),
    ("MCK", "Healthcare"),
    # Industrials (22)
    ("GE", "Industrials"),
    ("CAT", "Industrials"),
    ("RTX", "Industrials"),
    ("HON", "Industrials"),
    ("UNP", "Industrials"),
    ("ETN", "Industrials"),
    ("BA", "Industrials"),
    ("DE", "Industrials"),
    ("LMT", "Industrials"),
    ("UPS", "Industrials"),
    ("ADP", "Industrials"),
    ("TT", "Industrials"),
    ("PH", "Industrials"),
    ("WM", "Industrials"),
    ("NOC", "Industrials"),
    ("GD", "Industrials"),
    ("ITW", "Industrials"),
    ("EMR", "Industrials"),
    ("FDX", "Industrials"),
    ("CSX", "Industrials"),
    ("NSC", "Industrials"),
    ("URI", "Industrials"),
    # Consumer Staples (12)
    ("WMT", "Staples"),
    ("COST", "Staples"),
    ("PG", "Staples"),
    ("KO", "Staples"),
    ("PEP", "Staples"),
    ("PM", "Staples"),
    ("MDLZ", "Staples"),
    ("CL", "Staples"),
    ("MO", "Staples"),
    ("TGT", "Staples"),
    ("KR", "Staples"),
    ("KMB", "Staples"),
    # Energy (10)
    ("XOM", "Energy"),
    ("CVX", "Energy"),
    ("COP", "Energy"),
    ("EOG", "Energy"),
    ("SLB", "Energy"),
    ("WMB", "Energy"),
    ("MPC", "Energy"),
    ("PSX", "Energy"),
    ("VLO", "Energy"),
    ("OXY", "Energy"),
    # Materials, Real Estate & Utilities (13)
    ("LIN", "Materials"),
    ("SHW", "Materials"),
    ("FCX", "Materials"),
    ("ECL", "Materials"),
    ("APD", "Materials"),
    ("NEM", "Materials"),
    ("PLD", "Real Estate"),
    ("AMT", "Real Estate"),
    ("EQIX", "Real Estate"),
    ("NEE", "Utilities"),
    ("SO", "Utilities"),
    ("DUK", "Utilities"),
    ("CEG", "Utilities"),
)


def _parse_compact_number(raw: Any) -> float:
    text = str(raw or "").strip().replace(",", "").replace("$", "").upper()
    if not text or text in ("UNCH", "N/A", "--"):
        return 0.0
    mult = 1.0
    if text.endswith("T"):
        mult, text = 1e12, text[:-1]
    elif text.endswith("B"):
        mult, text = 1e9, text[:-1]
    elif text.endswith("M"):
        mult, text = 1e6, text[:-1]
    elif text.endswith("K"):
        mult, text = 1e3, text[:-1]
    try:
        return float(text) * mult
    except ValueError:
        return 0.0


def _load_us_market_map_cnbc() -> list[dict[str, Any]]:
    sector_map = dict(_US_FALLBACK_SYMBOLS)
    symbols = [sym for sym, _ in _US_FALLBACK_SYMBOLS]
    tiles: list[dict[str, Any]] = []
    seen: set[str] = set()
    for start in range(0, len(symbols), 50):
        batch = "|".join(symbols[start : start + 50])
        url = (
            "https://quote.cnbc.com/quote-html-webservice/restQuote/symbolType/symbol"
            f"?symbols={batch}&requestMethod=itv&noform=1&partnerId=2&fund=1&exthrs=1&output=json"
        )
        try:
            payload = _fetch_json_url(url)
            quotes = (payload.get("FormattedQuoteResult") or {}).get("FormattedQuote") or []
        except Exception as exc:
            logger.debug("CNBC market map fallback failed: %s", exc)
            continue
        if isinstance(quotes, dict):
            quotes = [quotes]
        for q in quotes:
            sym = str(q.get("symbol") or "").strip().upper()
            if not sym or sym in seen:
                continue
            price = _parse_compact_number(q.get("last"))
            pct_text = str(q.get("change_pct") or "0").replace("%", "").replace("+", "").strip()
            try:
                pct = float(pct_text)
            except ValueError:
                pct = 0.0
            mcap = _parse_compact_number(q.get("mktcapView"))
            if price <= 0.0 or mcap <= 0.0:
                continue
            seen.add(sym)
            tiles.append(
                {
                    "symbol_id": f"us-stock:{sym}",
                    "ticker": sym,
                    "price": price,
                    "change_pct": pct,
                    "weight": mcap,
                    "sector": sector_map.get(sym, ""),
                }
            )
    tiles.sort(key=lambda item: item["weight"], reverse=True)
    return tiles


def _load_us_market_map() -> list[dict[str, Any]]:
    seen: set[str] = set()
    tiles: list[dict[str, Any]] = []
    screeners = ("most_actives", "undervalued_large_caps", "growth_technology_stocks")
    for host in ("query1.finance.yahoo.com", "query2.finance.yahoo.com"):
        for scr in screeners:
            try:
                url = (
                    f"https://{host}/v1/finance/screener/predefined/saved"
                    f"?formatted=false&scrIds={scr}&count=100"
                )
                payload = _fetch_json_url(url)
                quotes = payload["finance"]["result"][0]["quotes"]
            except Exception as exc:
                logger.debug("Yahoo market map fetch failed (%s/%s): %s", host, scr, exc)
                continue
            for q in quotes:
                sym = str(q.get("symbol") or "").strip().upper()
                if not sym or "." in sym or "^" in sym or sym in seen:
                    continue
                price = float(q.get("regularMarketPrice") or 0.0)
                pct = float(q.get("regularMarketChangePercent") or 0.0)
                mcap = float(q.get("marketCap") or 0.0)
                if price <= 0.0 or mcap <= 0.0:
                    continue
                seen.add(sym)
                tiles.append(
                    {
                        "symbol_id": sym,
                        "ticker": sym,
                        "price": price,
                        "change_pct": pct,
                        "weight": mcap,
                        "sector": str(q.get("sectorDisp") or q.get("sector") or ""),
                    }
                )
        if tiles:
            break
    if not tiles:
        tiles = _load_us_market_map_cnbc()
    tiles.sort(key=lambda item: item["weight"], reverse=True)
    return tiles[:200]


_CRYPTO_QUOTES = ("USDT", "USDC", "BUSD", "FDUSD", "USD", "BTC", "ETH", "BNB", "EUR", "TRY")
_CRYPTO_BASES = frozenset(
    {
        "BTC",
        "ETH",
        "BNB",
        "SOL",
        "XRP",
        "ADA",
        "DOGE",
        "DOT",
        "MATIC",
        "POL",
        "AVAX",
        "LINK",
        "LTC",
        "BCH",
        "UNI",
        "ATOM",
        "NEAR",
        "APT",
        "ARB",
        "OP",
        "SUI",
        "TRX",
        "TON",
        "SHIB",
        "PEPE",
        "WIF",
        "AAVE",
        "MKR",
        "FIL",
        "ICP",
        "ETC",
        "XLM",
        "HBAR",
        "VET",
        "ALGO",
        "SAND",
        "MANA",
        "AXS",
        "GALA",
        "FTM",
        "RUNE",
        "INJ",
        "SEI",
        "TIA",
        "JUP",
        "PYTH",
        "STRK",
        "WLD",
        "FET",
        "RNDR",
        "RENDER",
        "TAO",
        "PENDLE",
        "ENA",
        "ONDO",
        "PAXG",
        "XAUT",
        "CAKE",
        "CRV",
        "LDO",
        "COMP",
        "SNX",
        "SUSHI",
        "1INCH",
        "GRT",
        "ENS",
        "CHZ",
        "APE",
        "GMT",
        "IMX",
        "BLUR",
        "DYDX",
        "GMX",
        "STX",
        "ORDI",
        "SATS",
        "BONK",
        "FLOKI",
        "NOT",
        "EIGEN",
        "ZRO",
        "ZK",
        "LISTA",
        "IO",
        "BB",
        "REZ",
        "OMNI",
        "SAGA",
        "TNSR",
        "W",
        "ETHFI",
        "BOME",
        "AEVO",
        "PORTAL",
        "PIXEL",
        "DYM",
        "ALT",
        "MANTA",
        "XAI",
        "AI",
        "NFP",
        "ACE",
        "JTO",
        "MEME",
        "MEMEFI",
        "KAS",
        "CRO",
        "OKB",
        "MNT",
        "BGB",
        "KCS",
        "GT",
        "NEO",
        "EOS",
        "IOTA",
        "XTZ",
        "THETA",
        "EGLD",
        "FLOW",
        "KAVA",
        "MINA",
        "ROSE",
        "CFX",
        "ZIL",
        "ONE",
        "CELO",
        "ANKR",
        "BAT",
        "ZRX",
        "ENJ",
        "HOT",
        "OMG",
        "QTUM",
        "RVN",
        "WAVES",
        "ZEC",
        "DASH",
        "XMR",
        "BSV",
        "USTC",
        "LUNC",
        "LUNA",
    }
)


def _extract_crypto_base(symbol: str) -> str | None:
    raw = symbol.strip().upper()
    if ":" in raw:
        raw = raw.rsplit(":", 1)[-1]
    if "." in raw:
        raw = raw.split(".", 1)[0]
    cleaned = "".join(ch for ch in raw if ch.isalnum())
    if cleaned.startswith("1000") and len(cleaned) > 4:
        cleaned = cleaned[4:]
    for quote in _CRYPTO_QUOTES:
        if cleaned.endswith(quote) and len(cleaned) > len(quote):
            base = cleaned[: -len(quote)]
            if base in _CRYPTO_BASES:
                return base.lower()
    if cleaned in _CRYPTO_BASES:
        return cleaned.lower()
    return None


_ALLOWED_LOGO_HOSTS = frozenset({"www.google.com", "assets.coincap.io"})
_MAX_LOGO_DIMENSION = 1024


def _fetch_logo_bytes(url: str) -> bytes | None:
    if url in _LOGO_CACHE:
        return _LOGO_CACHE[url]
    import io
    import urllib.parse
    import urllib.request

    from zonetrading_core.assistant.chart_assistant_transport import provider_urlopen

    parsed = urllib.parse.urlsplit(url)
    if parsed.scheme != "https" or (parsed.hostname or "").lower() not in _ALLOWED_LOGO_HOSTS:
        return None
    data: bytes | None = None
    try:
        req = urllib.request.Request(  # noqa: S310  https-only allowlisted logo URL
            url,
            headers={"User-Agent": "ZoneTrading/0.5", "Accept": "image/png,image/*;q=0.8"},
        )
        with provider_urlopen(req, 5.0) as resp:
            raw = resp.read(256 * 1024)
        if raw:
            try:
                from PIL import Image
            except ImportError:
                if raw.startswith(b"\x89PNG\r\n\x1a\n") or raw.startswith(b"\xff\xd8\xff"):
                    data = raw
            else:
                try:
                    with Image.open(io.BytesIO(raw)) as img:
                        if img.width <= _MAX_LOGO_DIMENSION and img.height <= _MAX_LOGO_DIMENSION:
                            converted = img.convert("RGBA")
                            buf = io.BytesIO()
                            converted.save(buf, format="PNG")
                            data = buf.getvalue()
                except Exception:
                    data = None
    except Exception:
        data = None
    if len(_LOGO_CACHE) >= _LOGO_CACHE_MAX:
        _LOGO_CACHE.clear()
    _LOGO_CACHE[url] = data
    return data


_EXTRA_BROKER_DOMAINS = (
    ("icmarkets", "icmarkets.com"),
    ("pepperstone", "pepperstone.com"),
    ("oanda", "oanda.com"),
    ("fxcm", "fxcm.com"),
    ("exness", "exness.com"),
    ("xmglobal", "xm.com"),
    ("forexcom", "forex.com"),
    ("eightcap", "eightcap.com"),
    ("fpmarkets", "fpmarkets.com"),
    ("tickmill", "tickmill.com"),
    ("iggroup", "ig.com"),
    ("igmarkets", "ig.com"),
    ("xtb", "xtb.com"),
    ("fbs", "fbs.com"),
    ("octafx", "octafx.com"),
    ("roboforex", "roboforex.com"),
    ("vantage", "vantagemarkets.com"),
    ("justmarkets", "justmarkets.com"),
    ("fxtm", "forextime.com"),
    ("hfm", "hfm.com"),
    ("hotforex", "hfm.com"),
    ("litefinance", "litefinance.org"),
    ("admiral", "admiralmarkets.com"),
    ("axi", "axi.com"),
    ("thinkmarkets", "thinkmarkets.com"),
    ("puprime", "puprime.com"),
    ("fusionmarkets", "fusionmarkets.com"),
    ("blackbull", "blackbull.com"),
    ("ftmo", "ftmo.com"),
    ("fundednext", "fundednext.com"),
    ("the5ers", "the5ers.com"),
    ("alpari", "alpari.com"),
    ("avatrade", "avatrade.com"),
    ("cmcmarkets", "cmcmarkets.com"),
    ("dukascopy", "dukascopy.com"),
    ("fxpro", "fxpro.com"),
    ("lmax", "lmax.com"),
    ("moneta", "monetamarkets.com"),
    ("naga", "naga.com"),
    ("nordfx", "nordfx.com"),
    ("plus500", "plus500.com"),
    ("saxo", "home.saxo"),
    ("swissquote", "swissquote.com"),
    ("tmgm", "tmgm.com"),
    ("windsor", "windsorbrokers.com"),
    ("zeromarkets", "zeromarkets.com"),
    ("metaquotes", "metaquotes.net"),
)


def _source_logo_url(registry: MarketDataRegistry, source: str) -> str | None:
    raw = source.strip()
    key = raw.lower()
    # Preserve exact case for mt5-<instance_id> lookups!
    meta = broker_sources.metadata(raw) or broker_sources.metadata(key)
    if not meta:
        for provider in registry.providers():
            if provider.id.lower() == key:
                meta = broker_sources.metadata(provider.id)
                break
    if meta.get("logoUrl"):
        return str(meta["logoUrl"])
    raw_identity = (
        f"{meta.get('company', '')} {meta.get('server', '')} "
        f"{meta.get('sourceLabel', '')} {raw}"
    ).casefold()
    identity = "".join(ch for ch in raw_identity if ch.isalnum())
    for token, domain in _EXTRA_BROKER_DOMAINS:
        if token in identity:
            return f"https://www.google.com/s2/favicons?domain={domain}&sz=64"
    provider = registry.get(raw) or registry.get(key)
    if provider is not None:
        payload = registry.source_payload(provider)
        if payload.get("logoUrl"):
            return str(payload["logoUrl"])
    if key.startswith("binance"):
        return "https://www.google.com/s2/favicons?domain=binance.com&sz=64"
    if key == "vn-stock":
        return "https://www.google.com/s2/favicons?domain=dnse.com.vn&sz=64"
    if key == "us-stock":
        return "https://www.google.com/s2/favicons?domain=finance.yahoo.com&sz=64"
    return None


def http_error(error: MarketDataError) -> HTTPException:
    return HTTPException(status_code=error.status_code, detail=error.detail())


def _call(action: Callable[[], Any]) -> Any:
    try:
        return action()
    except MarketDataError as error:
        raise http_error(error) from error


def _provider(registry: MarketDataRegistry, source: str) -> MarketDataProvider:
    provider = registry.get(source.strip().lower())
    if provider is None:
        raise HTTPException(
            404, {"code": "unknown_source", "message": "Unknown market data source."}
        )
    return provider


def _with_symbol_identity(
    registry: MarketDataRegistry, provider: MarketDataProvider, item: dict[str, Any]
) -> dict[str, Any]:
    code = str(item.get("code") or item.get("name") or "")
    broker = broker_sources.metadata(provider.id)
    return {
        **item,
        "id": registry.format(provider.id, code),
        "code": code,
        "source": provider.id,
        **{
            key: broker[key]
            for key in ("server", "brokerKey", "sourceLabel", "logoUrl")
            if broker.get(key)
        },
    }


def build_market_router(registry: MarketDataRegistry) -> APIRouter:
    router = APIRouter(prefix="/api/market", tags=["market-data"])

    @router.get("/sources")
    def sources(
        principal: Principal = Depends(market_principal),
    ) -> list[dict[str, Any]]:
        return [
            {
                **registry.source_payload(item),
                **broker_sources.metadata(item.id),
            }
            for item in broker_sources.visible_providers(registry.providers(), principal)
        ]

    @router.get("/symbols")
    def symbols(
        source: str | None = None,
        principal: Principal = Depends(market_principal),
    ) -> list[dict[str, Any]]:
        if source:
            require_data_source(principal, source)
            providers = [_provider(registry, source)]
        else:
            providers = broker_sources.visible_providers(registry.providers(), principal)
        result: list[dict[str, Any]] = []
        failure: HTTPException | None = None
        for provider in providers:
            try:
                rows = _call(provider.list_symbols)
            except HTTPException as error:
                # One failing source must not hide the others.
                failure = failure or error
                logger.info(
                    "Market source %s symbols unavailable (%s)",
                    provider.id,
                    error.status_code,
                )
                continue
            result.extend(_with_symbol_identity(registry, provider, row) for row in rows)
        if not result and failure is not None:
            raise failure
        return result

    @router.get("/candles/{symbol_id:path}")
    def candles(
        symbol_id: str,
        timeframe: str = Query("1m"),
        limit: int = Query(100, ge=1, le=100000),
        from_ms: int | None = Query(None, alias="from"),
        to_ms: int | None = Query(None, alias="to"),
        strict: bool = False,
        principal: Principal = Depends(market_principal),
    ) -> dict[str, Any]:
        provider, source, code = registry.resolve(symbol_id)
        require_data_source(principal, source)
        if provider is None:
            raise HTTPException(
                404,
                {"code": "unknown_source", "message": "Unknown market data source."},
            )
        payload = _call(
            lambda: provider.get_candles(
                code,
                timeframe,
                limit=limit,
                from_ms=from_ms,
                to_ms=to_ms,
                strict=strict,
            )
        )
        if source != MT5_SOURCE:
            payload = {**payload, "symbol": registry.format(source, payload["symbol"])}
        return {**payload, "source": source}

    @router.get("/tick/{symbol_id:path}")
    def tick(symbol_id: str, principal: Principal = Depends(market_principal)) -> dict[str, Any]:
        provider, source, code = registry.resolve(symbol_id)
        require_data_source(principal, source)
        if provider is None:
            raise HTTPException(
                404,
                {"code": "unknown_source", "message": "Unknown market data source."},
            )
        payload = _call(lambda: provider.get_tick(code))
        if source != MT5_SOURCE:
            payload = {**payload, "symbol": registry.format(source, payload["symbol"])}
        return {**payload, "requestedSymbol": symbol_id, "source": source}

    def _order_flow(symbol_id: str, principal: Principal):
        """Recorded exchange order flow; MT5 sources keep their /api/mt5 routes."""
        provider, source, code = registry.resolve(symbol_id)
        require_data_source(principal, source)
        if provider is None or not hasattr(provider, "stream_url"):
            raise HTTPException(
                501,
                {
                    "code": "capability_unsupported",
                    "message": "Order flow for this source is served by /api/mt5.",
                },
            )
        return provider, source, code

    @router.get("/footprint/{symbol_id:path}")
    def footprint(
        symbol_id: str,
        from_ms: int = Query(alias="from"),
        to_ms: int = Query(alias="to"),
        step: float = Query(gt=0),
        principal: Principal = Depends(market_principal),
    ) -> dict[str, Any]:
        from math import isfinite

        if not isfinite(step) or not 0 < to_ms - from_ms <= 3_600_000:
            raise HTTPException(400, "Footprint windows must be between 1 ms and 1 hour")
        provider, source, code = registry.resolve(symbol_id)
        require_data_source(principal, source)
        if source == MT5_SOURCE or source.startswith("mt5-"):
            from zonetrading_core.app import app as bridge_app
            from zonetrading_core.market import managed_market

            try:
                from zonetrading_core.mt5 import instances as mt5_instances

                iid = mt5_instances.instance_id_from_provider(source)
                handle = mt5_instances.get_handle(iid) if iid else managed_market.selected_handle()
            except ImportError:
                handle = managed_market.selected_handle()
            token = managed_market._bound.set(handle) if handle is not None else None
            try:
                payload = bridge_app.footprint(code, from_ms=from_ms, to_ms=to_ms, step=step)
            finally:
                if token is not None:
                    managed_market._bound.reset(token)
            return {**payload, "symbol": symbol_id}
        provider, source, code = _order_flow(symbol_id, principal)
        raise HTTPException(
            501,
            {
                "code": "capability_unsupported",
                "message": "Server-side exchange trade tape is not enabled on this host.",
            },
        )

    @router.get("/liquidity/{symbol_id:path}")
    def liquidity(
        symbol_id: str,
        from_ms: int = Query(alias="from"),
        to_ms: int = Query(alias="to"),
        timeframe: int = Query(60, ge=1, le=604800),
        step: float = Query(..., gt=0),
        anchor: int = 0,
        until: int | None = None,
        principal: Principal = Depends(market_principal),
    ) -> dict[str, Any]:
        from zonetrading_core.market.flow.liquidity_heatmap import (
            liquidity_payload,
            liquidity_service,
        )

        _order_flow(symbol_id, principal)
        return liquidity_payload(
            liquidity_service(), symbol_id, from_ms, to_ms, timeframe, step, anchor, until
        )

    @router.get("/depth/{symbol_id:path}")
    def depth(symbol_id: str, principal: Principal = Depends(market_principal)) -> dict[str, Any]:
        provider, _source, code = _order_flow(symbol_id, principal)
        return {**_call(lambda: provider.get_depth(code)), "symbol": symbol_id}

    @router.get("/logo")
    def logo(
        source: str = Query(default=""),
        symbol: str | None = Query(default=None),
    ) -> Response:
        urls: list[str] = []
        if symbol:
            base = _extract_crypto_base(symbol)
            if base:
                urls.append(f"https://assets.coincap.io/assets/icons/{base}@2x.png")
        broker_url = _source_logo_url(registry, source)
        if broker_url:
            urls.append(broker_url)
        for url in urls:
            data = _fetch_logo_bytes(url)
            if data:
                media = "image/jpeg" if data.startswith(b"\xff\xd8\xff") else "image/png"
                return Response(
                    content=data,
                    media_type=media,
                    headers={"Cache-Control": "public, max-age=86400"},
                )
        raise HTTPException(404, "Logo unavailable")

    @router.get("/map/{market}")
    def market_map(
        market: str,
        _principal: Principal = Depends(market_principal),
    ) -> dict[str, Any]:
        key = market.strip().lower()
        if key not in ("vn", "us"):
            raise HTTPException(404, "Unknown market map")
        now = time.monotonic()
        cached = _MAP_CACHE.get(key)
        if cached and now - cached[0] < _MAP_TTL_SECS:
            return {"market": key, "tiles": cached[1]}
        tiles = _load_vn_market_map() if key == "vn" else _load_us_market_map()
        if tiles:
            _MAP_CACHE[key] = (now, tiles)
        elif cached:
            tiles = cached[1]
        return {"market": key, "tiles": tiles}

    @router.get("/health")
    def health(
        source: str = MT5_SOURCE, principal: Principal = Depends(market_principal)
    ) -> dict[str, Any]:
        require_data_source(principal, source)
        provider = _provider(registry, source)
        return {**_call(provider.health), "source": provider.id}

    return router
