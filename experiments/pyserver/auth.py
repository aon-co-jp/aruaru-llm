"""メールのワンタイムパスワード。何もディスクに保存せず、コードはハッシュだけをメモリに持つ。表示・記録しない。
One-time password by e-mail. Nothing is written to disk; only hashes stay in memory."""
import hashlib
import hmac
import os
import re
import secrets
import smtplib
import time
from email.message import EmailMessage

TTL = 300
MAX_TRIES = 5
RESEND_AFTER = 60
SESSION_TTL = 3600  # 60 分 / 60 minutes
MAILS_PER_HOUR = 100
ADDRESS = re.compile(r"[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+")

pending = {}
sessions = {}  # token -> (expires, address hash)
sent_times = []


def configured():
    return bool(os.environ.get("SMTP_HOST"))


def owners():
    """管理の操作ができる持ち主のアドレス。 / Addresses allowed to use the owner functions."""
    return {a.strip().lower() for a in os.environ.get("ARUARU_ALLOWED_EMAILS", "").split(",") if a.strip()}


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def send_mail(address, code):
    message = EmailMessage()
    message["Subject"] = "aruaru-llm ワンタイムパスワード / one-time password"
    message["From"] = os.environ["SMTP_FROM"]
    message["To"] = address
    message.set_content("ワンタイムパスワード / One-time password:\n\n    %s\n\n5分間有効 / valid for 5 minutes" % code)
    message.add_alternative(
        '<html><body style="font-family:sans-serif"><p>ワンタイムパスワード / One-time password</p>'
        '<p style="font-size:56px;font-weight:bold;letter-spacing:8px;margin:16px 0">%s</p>'
        "<p>5分間有効 / valid for 5 minutes</p></body></html>" % code, subtype="html")
    with smtplib.SMTP_SSL(os.environ["SMTP_HOST"], int(os.environ.get("SMTP_PORT", "465")), timeout=15) as smtp:
        smtp.login(os.environ["SMTP_USER"], os.environ["SMTP_PASSWORD"])
        smtp.send_message(message)


def request_code(address, send=send_mail, now=time.time):
    address = address.strip().lower()
    if len(address) > 254 or not ADDRESS.fullmatch(address):
        return
    t = now()
    for key in [k for k, v in pending.items() if t - v["sent"] > TTL]:
        del pending[key]
    old = pending.get(digest(address))
    if old is not None and t - old["sent"] < RESEND_AFTER:
        return
    sent_times[:] = [s for s in sent_times if t - s < 3600]
    if len(sent_times) >= MAILS_PER_HOUR and address not in owners():
        return  # 迷惑メールの踏み台にしない / never become a mail cannon
    code = str(secrets.randbelow(1000000)).zfill(6)
    pending[digest(address)] = {"hash": digest(code), "sent": t, "tries": 0}
    sent_times.append(t)
    send(address, code)


def verify_code(address, code, now=time.time):
    who = digest(address.strip().lower())
    entry = pending.get(who)
    if entry is None or now() - entry["sent"] > TTL or entry["tries"] >= MAX_TRIES:
        return None
    entry["tries"] += 1
    if not hmac.compare_digest(entry["hash"], digest(code)):
        return None
    del pending[who]
    for token in [k for k, v in sessions.items() if v[0] <= now() or v[1] == who]:
        del sessions[token]  # 1 アドレスにつき 1 つ / one session per address
    token = secrets.token_urlsafe(32)
    sessions[token] = (now() + SESSION_TTL, who)
    return token


def valid_session(token, now=time.time):
    return sessions.get(token, (0, ""))[0] > now()


def is_owner(token, now=time.time):
    return valid_session(token, now) and sessions[token][1] in {digest(a) for a in owners()}


def active(now=time.time):
    return sum(v[0] > now() for v in sessions.values())
