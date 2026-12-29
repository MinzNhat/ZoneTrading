import zonetrading_connector


def test_the_package_says_what_it_is():
    assert "MT5" in (zonetrading_connector.__doc__ or "")
