import consent
import worker


def make(tmp_path, kinds, answers):
    asked = []
    c = consent.Consent("https://example.com", ask=lambda k: asked.append(k) or answers.pop(0),
                        detect=lambda s: kinds.pop(0), store=tmp_path / "c.json")
    return c, asked


def test_wifi_is_asked_once_and_remembered(tmp_path):
    c, asked = make(tmp_path, ["wifi", "wifi"], [True])
    assert c.allowed() and c.allowed() and asked == ["wifi"]
    again, asked_again = make(tmp_path, ["wifi"], [])
    assert again.allowed() and asked_again == []


def test_mobile_is_asked_every_time_it_is_used_again(tmp_path):
    c, asked = make(tmp_path, ["mobile", "mobile", "wifi", "mobile"], [True, True, False])
    assert [c.allowed() for _ in range(4)] == [True, True, True, False]
    assert asked == ["mobile", "wifi", "mobile"]
    assert "mobile" not in c.remembered()


def test_nothing_is_sent_without_permission():
    sent = []
    assert not worker.once("https://x", "t", "p", "phone", send=lambda *a: sent.append(a), allowed=lambda: False)
    assert sent == []


def test_route_detection_and_languages():
    class Out:
        stdout = "1.1.1.1 via 10.0.0.1 dev rmnet_data0 src 10.0.0.2"
    assert consent.connection("https://example.com", run=lambda *a, **k: Out()) == "mobile"
    assert consent.connection("http://127.0.0.1:8190") == "usb"
    assert consent.kind_of("wlan0") == "wifi" and consent.kind_of("tun0") == "unknown"
    assert len(consent.MESSAGES) == 14
