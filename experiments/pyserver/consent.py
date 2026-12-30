"""Detect how a phone or tablet is connected, and ask before using it.
スマホ・タブレットの接続(PC直結/モバイル通信/Wi-Fi/Bluetooth)を判別し、使う前に許可を取る。

Mobile data (and anything we cannot identify): ask every time the device goes onto it; the answer is not saved.
Wi-Fi, Bluetooth and a direct PC (USB) link: ask once and remember. Without a "yes" nothing is sent."""
import json
import os
import subprocess
import sys
from pathlib import Path
from urllib.parse import urlparse

STORE = Path.home() / ".aruaru-consent.json"
REMEMBERED = ("usb", "wifi", "bluetooth")
# interface name prefixes used by Android
PREFIXES = (("wlan", "wifi"), ("swlan", "wifi"), ("rmnet", "mobile"), ("ccmni", "mobile"), ("pdp", "mobile"),
            ("bt-pan", "bluetooth"), ("bnep", "bluetooth"), ("rndis", "usb"), ("usb", "usb"))


def kind_of(interface: str) -> str:
    return next((kind for prefix, kind in PREFIXES if interface.startswith(prefix)), "unknown")


def connection(server: str, run=subprocess.run) -> str:
    """'usb' | 'wifi' | 'bluetooth' | 'mobile' | 'unknown', judged by the route actually used."""
    if urlparse(server).hostname in ("127.0.0.1", "localhost", "::1"):
        return "usb"  # the PC's port forwarded over the cable (adb reverse)
    try:
        words = run(["ip", "route", "get", "1.1.1.1"], capture_output=True, text=True, timeout=10).stdout.split()
        return kind_of(words[words.index("dev") + 1])
    except (OSError, ValueError, IndexError, subprocess.SubprocessError):
        return "unknown"


MESSAGES = (
    ("English", "Allow this device to help aruaru-llm process work? Mobile data may be charged."),
    ("日本語", "この端末を aruaru-llm の分散処理に使ってよいですか?モバイル通信は料金がかかることがあります。"),
    ("简体中文", "是否允许本设备参与 aruaru-llm 的分布式处理?使用移动数据可能产生费用。"),
    ("繁體中文(台灣)", "是否允許本裝置參與 aruaru-llm 的分散式處理?使用行動數據可能產生費用。"),
    ("한국어", "이 기기를 aruaru-llm 분산 처리에 사용해도 될까요? 모바일 데이터 요금이 부과될 수 있습니다."),
    ("Русский", "Разрешить этому устройству участвовать в обработке aruaru-llm? Мобильный трафик может оплачиваться."),
    ("Українська", "Дозволити цьому пристрою брати участь в обробці aruaru-llm? Мобільний трафік може бути платним."),
    ("فارسی", "آیا اجازه می‌دهید این دستگاه در پردازش aruaru-llm کمک کند؟ استفاده از دادهٔ همراه ممکن است هزینه داشته باشد."),
    ("العربية", "هل تسمح لهذا الجهاز بالمساعدة في معالجة aruaru-llm؟ قد تُحتسب رسوم على بيانات الهاتف."),
    ("Deutsch", "Darf dieses Gerät bei der Verarbeitung von aruaru-llm helfen? Mobile Daten können Kosten verursachen."),
    ("Français", "Autoriser cet appareil à participer aux traitements d'aruaru-llm ? Les données mobiles peuvent être facturées."),
    ("Italiano", "Consentire a questo dispositivo di aiutare l'elaborazione di aruaru-llm? I dati mobili possono avere un costo."),
    ("Filipino", "Payagan ba ang device na ito na tumulong sa pagproseso ng aruaru-llm? Maaaring may bayad ang mobile data."),
    ("Bahasa Melayu", "Benarkan peranti ini membantu pemprosesan aruaru-llm? Data mudah alih mungkin dikenakan bayaran."),
)


def screen(kind: str) -> str:
    lines = ["=" * 40, f"aruaru-llm  [{kind}]", "=" * 40]
    for name, text in MESSAGES:
        lines += [f"■ {name}", text]
    return "\n".join(lines + ["=" * 40, "yes / no (はい / いいえ): "])


def ask_on_screen(kind: str) -> bool:
    if not sys.stdin.isatty():
        return False  # nobody to ask
    print("\033[2J\033[H" + screen(kind), end="", flush=True)
    try:
        return input().strip().lower() in ("yes", "y", "はい")
    except EOFError:
        return False


class Consent:
    def __init__(self, server: str, ask=ask_on_screen, detect=connection, store=STORE):
        self.server, self.ask, self.detect, self.store = server, ask, detect, Path(store)
        self.current, self.answer = None, False  # for the connection in use now

    def remembered(self) -> list:
        try:
            saved = json.loads(self.store.read_text(encoding="utf-8"))
            return [k for k in saved if k in REMEMBERED]
        except (OSError, ValueError, TypeError):
            return []

    def allowed(self) -> bool:
        kind = self.detect(self.server)
        if kind == self.current:
            return self.answer  # asked already; a "no" is not repeated until the connection changes
        self.current = kind
        if kind in self.remembered():
            self.answer = True
        else:
            self.answer = bool(self.ask(kind))
            if self.answer and kind in REMEMBERED:
                try:
                    self.store.write_text(json.dumps(self.remembered() + [kind]), encoding="utf-8")
                    os.chmod(self.store, 0o600)
                except OSError:
                    pass  # ask again next time
        return self.answer
