"""メールのワンタイムパスワード。コードはハッシュだけを保持し、表示・記録しない。"""
import hashlib
import hmac
import os
import secrets
import smtplib
import time
from email.message import EmailMessage

TTL = 300
MAX_TRIES = 5
RESEND_AFTER = 60
SESSION_TTL = 12 * 3600

pending = {}
sessions = {}


def allowed_addresses():
    return {a.strip().lower() for a in os.environ.get("ARUARU_ALLOWED_EMAILS", "").split(",") if a.strip()}


def digest(code):
    return hashlib.sha256(code.encode()).hexdigest()


def send_mail(address, code):
    message = EmailMessage()
    message["Subject"] = "aruaru-llm login code"
    message["From"] = os.environ["SMTP_FROM"]
    message["To"] = address
    message.set_content("Login code / ログインコード: " + code)
    with smtplib.SMTP_SSL(os.environ["SMTP_HOST"], int(os.environ.get("SMTP_PORT", "465")), timeout=15) as smtp:
        smtp.login(os.environ["SMTP_USER"], os.environ["SMTP_PASSWORD"])
        smtp.send_message(message)


def request_code(address, send=send_mail, now=time.time):
    address = address.strip().lower()
    if address not in allowed_addresses():
        return
    old = pending.get(address)
    if old is not None and now() - old["sent"] < RESEND_AFTER:
        return
    code = str(secrets.randbelow(1000000)).zfill(6)
    pending[address] = {"hash": digest(code), "sent": now(), "tries": 0}
    send(address, code)


def verify_code(address, code, now=time.time):
    address = address.strip().lower()
    entry = pending.get(address)
    if entry is None or now() - entry["sent"] > TTL or entry["tries"] >= MAX_TRIES:
        return None
    entry["tries"] += 1
    if not hmac.compare_digest(entry["hash"], digest(code)):
        return None
    del pending[address]
    token = secrets.token_urlsafe(32)
    sessions[token] = now() + SESSION_TTL
    return token


def valid_session(token, now=time.time):
    return sessions.get(token, 0) > now()
