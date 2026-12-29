"""aruaru-llm の Python 試作(FastAPI)。呼び出しは POST + JSON だけ。"""
from pathlib import Path

import httpx
from fastapi import FastAPI, Header, HTTPException
from fastapi.responses import HTMLResponse
from pydantic import BaseModel

import auth
import model
import monitor

app = FastAPI(title="aruaru-llm prototype")


class CodeRequest(BaseModel):
    email: str


class VerifyRequest(BaseModel):
    email: str
    code: str


class Task(BaseModel):
    task: str


def require_login(authorization):
    token = authorization.removeprefix("Bearer ")
    if not auth.valid_session(token):
        raise HTTPException(status_code=401, detail="login required")


@app.get("/", response_class=HTMLResponse)
def page():
    return Path(__file__).with_name("index.html").read_text(encoding="utf-8")


@app.post("/aruaru.Auth/RequestCode")
def request_code(body: CodeRequest):
    try:
        auth.request_code(body.email)
    except (KeyError, OSError):
        raise HTTPException(status_code=503, detail="mail is not configured or failed")
    return {"ok": True}


@app.post("/aruaru.Auth/VerifyCode")
def verify_code(body: VerifyRequest):
    token = auth.verify_code(body.email, body.code)
    if token is None:
        raise HTTPException(status_code=401, detail="wrong or expired code")
    return {"token": token}


@app.post("/aruaru.System/Usage")
def usage(authorization: str = Header(default="")):
    require_login(authorization)
    return monitor.usage()


@app.post("/aruaru.Code/Write")
def write(body: Task, authorization: str = Header(default="")):
    require_login(authorization)
    if not body.task.strip() or len(body.task) > 20000:
        raise HTTPException(status_code=400, detail="task must be 1-20000 characters")
    try:
        return {"code": model.write_code(body.task)}
    except (ValueError, KeyError, httpx.HTTPError):
        raise HTTPException(status_code=503, detail="local model server is not available")
