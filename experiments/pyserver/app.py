"""aruaru-llm の Python 試作(FastAPI)。呼び出しは POST + JSON だけ。"""
import hmac
import os
from pathlib import Path

import httpx
from fastapi import FastAPI, Header, HTTPException, Request
from fastapi.responses import HTMLResponse, JSONResponse, Response
from pydantic import BaseModel

import auth
import dispatch
import model
import monitor
import rust_bridge

app = FastAPI(title="aruaru-llm prototype", docs_url=None, redoc_url=None, openapi_url=None)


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


work = dispatch.Dispatcher()


class Order(BaseModel):
    order: list[str]


class Job(BaseModel):
    kind: str
    payload: dict = {}


class Heartbeat(BaseModel):
    name: str
    device: str
    abilities: list[str]


class Report(BaseModel):
    name: str
    job_id: int
    ok: bool
    result: str = ""


def require_worker(token):
    expected = os.environ.get("ARUARU_WORKER_TOKEN", "")
    if len(expected) < 32 or not hmac.compare_digest(expected.encode(), token.encode()):
        raise HTTPException(status_code=401, detail="worker token required")


def checked(action):
    try:
        return action()
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error))


@app.post("/aruaru.Work/SetDevices")
def set_devices(body: Order, authorization: str = Header(default="")):
    require_login(authorization)
    checked(lambda: work.prefer(body.order))
    return {"order": work.order}


@app.post("/aruaru.Work/Status")
def work_status():
    return work.status()  # only online flags and the order: no names, jobs or addresses


@app.post("/aruaru.Work/Submit")
def submit(body: Job, authorization: str = Header(default="")):
    require_login(authorization)
    return {"job_id": checked(lambda: work.submit(body.kind, body.payload))}


@app.post("/aruaru.Work/Take")
def take(body: Heartbeat, x_worker_token: str = Header(default="")):
    require_worker(x_worker_token)
    checked(lambda: work.heartbeat(body.name, body.device, body.abilities))
    return {"job": work.take(body.name)}


@app.post("/aruaru.Work/Report")
def report(body: Report, x_worker_token: str = Header(default="")):
    require_worker(x_worker_token)
    return {"accepted": work.report(body.name, body.job_id, body.ok, body.result[:20000])}


@app.post("/aruaru_llm.Llm/{method}")
def rust_method(method: str, body: dict, authorization: str = Header(default="")):
    require_login(authorization)
    if method not in rust_bridge.METHODS:
        raise HTTPException(status_code=404, detail="not available")
    try:
        response = rust_bridge.call(method, body)
        return JSONResponse(response.json(), status_code=response.status_code)
    except (ValueError, httpx.HTTPError):
        raise HTTPException(status_code=503, detail="the Rust version is not available")


# 同じドメインで前からあるサイトを残す: 知らない経路は ARUARU_HOME_URL へそのまま渡す。
# Keep the site that already lives on this domain: unknown paths go to ARUARU_HOME_URL unchanged.
HOP = {"connection", "keep-alive", "transfer-encoding", "upgrade", "te", "trailer", "content-length",
       "content-encoding", "proxy-authorization", "proxy-authenticate"}


async def pass_to_home(request: Request, path: str) -> Response:
    base = os.environ.get("ARUARU_HOME_URL", "")
    if not base:
        raise HTTPException(status_code=404, detail="Not Found")
    body = bytearray()
    async for chunk in request.stream():
        body += chunk
        if len(body) > 10_000_000:
            raise HTTPException(status_code=413, detail="too large")
    url = httpx.URL(base).copy_with(path=path, query=request.url.query.encode() or None)
    headers = [(k, v) for k, v in request.headers.items() if k.lower() not in HOP]
    try:
        async with httpx.AsyncClient(timeout=30) as client:
            reply = await client.request(request.method, url, headers=headers, content=bytes(body))
    except httpx.HTTPError:
        raise HTTPException(status_code=502, detail="the previous site is not available")
    out = Response(reply.content, status_code=reply.status_code)
    for key, value in reply.headers.multi_items():
        if key.lower() not in HOP:
            out.headers.append(key, value)
    return out


@app.api_route("/home", methods=["GET", "HEAD"])
async def previous_top(request: Request):
    return await pass_to_home(request, "/")


@app.api_route("/{path:path}", methods=["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"])
async def previous_site(path: str, request: Request):
    return await pass_to_home(request, "/" + path)
