"""Shared contract fixture verification between ZoneTrading Core and zt-protocol.

Set ``ZT_UPDATE_FIXTURES=1`` to regenerate ``crates/zt-protocol/fixtures/*.json``
after an intentional contract change.
"""

from __future__ import annotations

import json
import os
import tempfile
import unittest
from pathlib import Path
from typing import Any
from unittest.mock import patch

from fastapi.testclient import TestClient

from zonetrading_core.accounts import user_access
from zonetrading_core.app.app import create_app

REPO_ROOT = Path(__file__).resolve().parents[4]
FIXTURES_DIR = REPO_ROOT / "crates" / "zt-protocol" / "fixtures"


def _type_tag(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "bool"
    if isinstance(value, (int, float)):
        return "number"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "array"
    if isinstance(value, dict):
        return "object"
    return type(value).__name__


def _assert_same_shape(
    test: unittest.TestCase, actual: Any, expected: Any, path: str = "$"
) -> None:
    test.assertEqual(
        _type_tag(actual),
        _type_tag(expected),
        f"Type mismatch at {path}: actual={actual!r}, expected={expected!r}",
    )
    if isinstance(expected, dict):
        test.assertEqual(
            set(actual.keys()),
            set(expected.keys()),
            f"Key set mismatch at {path}",
        )
        for key in expected:
            _assert_same_shape(test, actual[key], expected[key], f"{path}.{key}")
    elif isinstance(expected, list):
        test.assertEqual(len(actual), len(expected), f"Array length mismatch at {path}")
        for idx, (a_item, e_item) in enumerate(zip(actual, expected, strict=True)):
            _assert_same_shape(test, a_item, e_item, f"{path}[{idx}]")


def _sample_workspace_document() -> dict[str, Any]:
    return {
        "schemaVersion": 2,
        "id": "ws-1",
        "name": "Main",
        "layout": {
            "schemaVersion": 1,
            "id": "layout-1",
            "arrangement": "1",
            "activePaneId": "p1",
            "panes": [
                {
                    "id": "p1",
                    "symbol": "vn-stock:VNM",
                    "timeframe": "1d",
                }
            ],
        },
    }


def _collect_responses() -> dict[str, Any]:
    with tempfile.TemporaryDirectory() as tmp:
        db_path = Path(tmp) / "users.sqlite3"
        env = {
            "OPENCHARTS_USERS_DB": str(db_path),
            "ZONETRADING_DATA_DIR": tmp,
            "ZONETRADING_GUEST_ACCESS": "true",
            "ZONETRADING_MARKET_PROVIDERS": "vn-stock",
        }
        fake_symbols = [
            {
                "id": "VNM",
                "name": "VNM",
                "displayName": "Vinamilk",
                "category": "STOCK",
                "digits": 0,
                "point": 1.0,
                "isActive": True,
            }
        ]
        fake_candles = {
            "symbol": "VNM",
            "timeframe": "1d",
            "candles": [
                {
                    "time": 1700000000,
                    "timestamp": "2023-11-14T22:13:20+00:00",
                    "open": 70.0,
                    "high": 71.0,
                    "low": 69.5,
                    "close": 70.5,
                    "volume": 1200.0,
                }
            ],
        }
        with (
            patch.dict(os.environ, env, clear=False),
            patch(
                "zonetrading_core.market.data.vn_provider.VnStockProvider.list_symbols",
                return_value=fake_symbols,
            ),
            patch(
                "zonetrading_core.market.data.vn_provider.VnStockProvider.get_candles",
                return_value=fake_candles,
            ),
        ):
            user_access.invalidate_cache()
            user_access.create_user("owner@example.com", "Password123!", display_name="Owner")
            application = create_app()
            with TestClient(application) as client:
                cfg = client.get("/api/auth/config")
                assert cfg.status_code == 200

                login_resp = client.post(
                    "/api/auth/login",
                    json={"email": "owner@example.com", "password": "Password123!"},
                )
                assert login_resp.status_code == 200
                login_body = login_resp.json()
                hdr = {"Authorization": f"Bearer {login_body['accessToken']}"}

                me_resp = client.get("/api/auth/me", headers=hdr)
                assert me_resp.status_code == 200

                ws_put_resp = client.put(
                    "/api/workspaces/ws-1",
                    headers=hdr,
                    json={"revision": 0, "document": _sample_workspace_document()},
                )
                assert ws_put_resp.status_code == 200, ws_put_resp.text

                ws_list_resp = client.get("/api/workspaces", headers=hdr)
                assert ws_list_resp.status_code == 200

                prefs_resp = client.get("/api/profile/preferences", headers=hdr)
                assert prefs_resp.status_code == 200

                cs_resp = client.get("/api/profile/chart-settings", headers=hdr)
                assert cs_resp.status_code == 200

                drawings_resp = client.get("/api/profile/drawings/XAUUSD", headers=hdr)
                assert drawings_resp.status_code == 200

                paper_put_resp = client.put(
                    "/api/profile/paper",
                    headers=hdr,
                    json={"revision": 0, "document": {"book": '{"balance":10000}'}},
                )
                assert paper_put_resp.status_code == 200

                sources_resp = client.get("/api/market/sources", headers=hdr)
                assert sources_resp.status_code == 200

                symbols_resp = client.get("/api/market/symbols?source=vn-stock", headers=hdr)
                assert symbols_resp.status_code == 200

                candles_resp = client.get(
                    "/api/market/candles/vn-stock:VNM?timeframe=1d&limit=1", headers=hdr
                )
                assert candles_resp.status_code == 200

                state_resp = client.get("/api/trading/state", headers=hdr)
                assert state_resp.status_code == 200

                history_resp = client.get("/api/trading/history", headers=hdr)
                assert history_resp.status_code == 200

                conn_resp = client.get("/api/connector", headers=hdr)
                assert conn_resp.status_code == 200

                apps_resp = client.get("/api/apps", headers=hdr)
                assert apps_resp.status_code == 200

                ai_link_resp = client.post("/api/ai/link", headers=hdr)
                assert ai_link_resp.status_code == 200
                ai_link_body = ai_link_resp.json()

                # Deterministic placeholders for generated tokens/IDs/timestamps.
                sanitized_user = {
                    **me_resp.json(),
                    "id": "00000000-0000-0000-0000-000000000001",
                    "createdAt": "2026-01-01T00:00:00+00:00",
                }
                sanitized_login = {
                    **login_body,
                    "accessToken": "example-access-token",
                    "refreshToken": "example-refresh-token",
                    "user": sanitized_user,
                }
                sanitized_ai_link = {
                    **ai_link_body,
                    "link": "ztm_example_link_token",
                    "url": "http://testserver/mcp/ztm_example_link_token",
                }

                def _norm_ts(obj: Any) -> Any:
                    if isinstance(obj, dict):
                        out = {}
                        for k, v in obj.items():
                            if k == "updatedAt" and isinstance(v, str):
                                out[k] = "2026-01-01T00:00:00+00:00"
                            elif k == "asOf" and isinstance(v, int):
                                out[k] = 1700000000000
                            else:
                                out[k] = _norm_ts(v)
                        return out
                    if isinstance(obj, list):
                        return [_norm_ts(item) for item in obj]
                    return obj

                return {
                    "auth_config": cfg.json(),
                    "auth_login": sanitized_login,
                    "auth_me": sanitized_user,
                    "workspaces_put": _norm_ts(ws_put_resp.json()),
                    "workspaces_list": _norm_ts(ws_list_resp.json()),
                    "profile_preferences": _norm_ts(prefs_resp.json()),
                    "profile_chart_settings": _norm_ts(cs_resp.json()),
                    "profile_drawings": _norm_ts(drawings_resp.json()),
                    "profile_paper": _norm_ts(paper_put_resp.json()),
                    "market_sources": sources_resp.json(),
                    "market_symbols": symbols_resp.json(),
                    "market_candles": candles_resp.json(),
                    "trading_state": _norm_ts(state_resp.json()),
                    "trading_history": history_resp.json(),
                    "connector_list": conn_resp.json(),
                    "apps": apps_resp.json(),
                    "ai_link": sanitized_ai_link,
                }


class ContractFixtureTests(unittest.TestCase):
    def test_server_responses_match_protocol_fixtures(self) -> None:
        responses = _collect_responses()
        update = os.environ.get("ZT_UPDATE_FIXTURES") == "1"
        if update:
            FIXTURES_DIR.mkdir(parents=True, exist_ok=True)
            for name, payload in responses.items():
                path = FIXTURES_DIR / f"{name}.json"
                path.write_text(
                    json.dumps(payload, indent=2, ensure_ascii=False) + "\n",
                    encoding="utf-8",
                    newline="\n",
                )

        for name, actual in responses.items():
            path = FIXTURES_DIR / f"{name}.json"
            self.assertTrue(
                path.is_file(),
                f"Missing fixture {path}; run with ZT_UPDATE_FIXTURES=1 to generate.",
            )
            expected = json.loads(path.read_text(encoding="utf-8"))
            with self.subTest(fixture=name):
                _assert_same_shape(self, actual, expected)


if __name__ == "__main__":
    unittest.main()
