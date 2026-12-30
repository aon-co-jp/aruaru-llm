"""aruaru-llm の Python 試作(FastAPI)。呼び出しは POST + JSON だけ。"""
import hmac
import os
from pathlib import Path

import httpx
from fastapi import FastAPI, Header, HTTPException, Request
from fastapi.middleware.cors import CORSMiddleware
from fastapi.staticfiles import StaticFiles
from fastapi.responses import HTMLResponse, JSONResponse, Response
from pydantic import BaseModel

import auth
import checker
import dispatch
import model
import project
import public
import monitor
import rust_bridge
import vsix

app = FastAPI(title="aruaru-llm prototype", docs_url=None, redoc_url=None, openapi_url=None)
# runo.tokyo の画面から呼び出せるようにする。Cookie は使わない。 / Allow the runo.tokyo page; no cookies are used.
app.add_middleware(CORSMiddleware, allow_origins=["https://runo.tokyo", "https://www.runo.tokyo"],
                   allow_methods=["GET", "POST"], allow_headers=["content-type", "authorization"])
if os.path.isdir(os.environ.get("ARUARU_INTRO", "")):
    app.mount("/intro", StaticFiles(directory=os.environ["ARUARU_INTRO"], html=True))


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


def require_owner(authorization):
    require_login(authorization)
    if not auth.is_owner(authorization.removeprefix("Bearer ")):
        raise HTTPException(status_code=403, detail="owner only")


FULL = "只今いっぱいで、これ以上ログイン出来ない状況で御座います / full: no more logins right now"


def full():
    limit = int(os.environ.get("ARUARU_MAX_USERS", "5"))
    return auth.active() >= limit or work.full()


def check_room(address):
    if full() and address.strip().lower() not in auth.owners():
        raise HTTPException(status_code=503, detail=FULL)


@app.get("/download/aruaru-llm.vsix")
def download_extension():
    return Response(vsix.build(), media_type="application/octet-stream",
                    headers={"content-disposition": "attachment; filename=aruaru-llm.vsix"})


@app.get("/download/install-vscode.bat")
def download_installer():
    return Response(vsix.INSTALLER.encode(), media_type="application/octet-stream",
                    headers={"content-disposition": "attachment; filename=install-vscode.bat"})


@app.get("/i18n.json")
def i18n():
    return Response(Path(__file__).with_name("i18n.json").read_bytes(), media_type="application/json")


@app.get("/", response_class=HTMLResponse)
def page():
    return Path(__file__).with_name("index.html").read_text(encoding="utf-8")


@app.post("/aruaru.Auth/RequestCode")
def request_code(body: CodeRequest):
    check_room(body.email)
    try:
        auth.request_code(body.email)
    except (KeyError, OSError):
        raise HTTPException(status_code=503, detail="mail is not configured or failed")
    return {"ok": True}


@app.post("/aruaru.Auth/VerifyCode")
def verify_code(body: VerifyRequest):
    check_room(body.email)
    token = auth.verify_code(body.email, body.code)
    if token is None:
        raise HTTPException(status_code=401, detail="wrong or expired code")
    return {"token": token}


@app.post("/aruaru.System/Usage")
def usage(authorization: str = Header(default="")):
    require_owner(authorization)
    return monitor.usage()


@app.post("/aruaru.Code/Write")
def write(body: Task, authorization: str = Header(default="")):
    require_owner(authorization)
    if not body.task.strip() or len(body.task) > 20000:
        raise HTTPException(status_code=400, detail="task must be 1-20000 characters")
    try:
        return {"code": model.write_code(body.task)}
    except (ValueError, KeyError, httpx.HTTPError):
        raise HTTPException(status_code=503, detail="local model server is not available")


class Turn(BaseModel):
    role: str
    content: str


class Attachment(BaseModel):
    name: str
    text: str


class Conversation(BaseModel):
    messages: list[Turn]
    attachments: list[Attachment] = []


@app.post("/aruaru.Chat/Send")
def chat(body: Conversation, authorization: str = Header(default="")):
    """ChatGPT のような会話。添付は文字のファイルだけで、データとして渡し、実行しない。"""
    require_owner(authorization)
    turns = [{"role": t.role, "content": t.content} for t in body.messages]
    size = sum(len(t["content"]) for t in turns) + sum(len(a.text) for a in body.attachments)
    if not turns or len(turns) > 40 or len(body.attachments) > 5 or size > 100_000 \
            or turns[-1]["role"] != "user" or any(t["role"] not in ("user", "assistant") for t in turns):
        raise HTTPException(status_code=400, detail="invalid conversation")
    for a in body.attachments:
        turns[-1]["content"] += "\n\n[attached file: %s]\n%s" % (a.name[:200], a.text)
    try:
        return {"reply": model.chat(turns)}
    except (ValueError, KeyError, httpx.HTTPError):
        raise HTTPException(status_code=503, detail="local model server is not available")


class BuildRequest(BaseModel):
    task: str
    files: dict[str, str] = {}


@app.post("/aruaru.Project/Build")
def build_project(body: BuildRequest, authorization: str = Header(default="")):
    """Web サイトやスマホ用 Web アプリのファイル一式を作る(実行しない)。"""
    require_owner(authorization)
    try:
        if not body.task.strip() or len(body.task) > 20_000:
            raise ValueError("invalid task")
        project.check(body.files)
    except ValueError:
        raise HTTPException(status_code=400, detail="invalid request")
    try:
        result = project.build(model.chat(project.messages(body.task, body.files)), body.files)
    except (ValueError, KeyError, httpx.HTTPError):
        raise HTTPException(status_code=503, detail="local model server is not available or its answer was unusable")
    return result


work = dispatch.Dispatcher()


class Order(BaseModel):
    order: list[str]


class Job(BaseModel):
    kind: str
    payload: dict = {}


class Heartbeat(BaseModel):
    load: dict[str, float] = {}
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


class PublicRequest(BaseModel):
    mode: str
    task: str
    files: dict[str, str] = {}
    attachments: list[Attachment] = []
    refs: str = ""
    teach: bool = False


class PublicJob(BaseModel):
    job_id: int
    key: str


@app.post("/aruaru.Public/Ask")
def public_ask(body: PublicRequest, request: Request, authorization: str = Header(default="")):
    if auth.configured():  # メールを設定するまではログインなし / no login until mail is configured
        require_login(authorization)
    # 前段のプロキシが足した末尾の値を使う / the last entry is the one added by our own proxy
    caller = request.headers.get("x-forwarded-for", "").split(",")[-1].strip() or request.client.host
    if checker.blocked(body.task + "\n" + body.refs):
        raise HTTPException(status_code=403, detail="違反のおそれがある依頼は受け付けません / refused by the checker")
    try:
        job_id, key = public.ask(work, caller, body.mode, body.task, body.files,
                                 extra=public.extra(body.attachments, body.refs, body.teach))
    except ValueError:
        raise HTTPException(status_code=400, detail="依頼が空か長すぎます / empty or too long")
    except LookupError:
        raise HTTPException(status_code=503, detail="ただいまパソコンがオフラインです / the PC is offline")
    except PermissionError:
        raise HTTPException(status_code=429, detail="混み合っています。少し待ってください / busy, try later")
    return {"job_id": job_id, "key": key}


@app.post("/aruaru.Public/Result")
def public_result(body: PublicJob):
    try:
        return public.result(work, body.job_id, body.key)
    except LookupError:
        raise HTTPException(status_code=404, detail="not found")


@app.post("/aruaru.Work/SetDevices")
def set_devices(body: Order, authorization: str = Header(default="")):
    require_owner(authorization)
    checked(lambda: work.prefer(body.order))
    return {"order": work.order}


@app.post("/aruaru.Work/Status")
def work_status():
    return {**work.status(), "full": full(), "login": auth.configured()}  # only online flags and the order: no names, jobs or addresses


@app.post("/aruaru.Work/Submit")
def submit(body: Job, authorization: str = Header(default="")):
    require_owner(authorization)
    return {"job_id": checked(lambda: work.submit(body.kind, body.payload))}


@app.post("/aruaru.Work/Take")
def take(body: Heartbeat, x_worker_token: str = Header(default="")):
    require_worker(x_worker_token)
    checked(lambda: work.heartbeat(body.name, body.device, body.abilities, body.load))
    return {"job": work.take(body.name)}


@app.post("/aruaru.Work/Report")
def report(body: Report, x_worker_token: str = Header(default="")):
    require_worker(x_worker_token)
    return {"accepted": work.report(body.name, body.job_id, body.ok, body.result[:100_000])}


@app.post("/aruaru_llm.Llm/{method}")
def rust_method(method: str, body: dict, authorization: str = Header(default="")):
    require_owner(authorization)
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


# RFastAPI(Rust の経路照合)は明示して有効にしたときだけ。結果は FastAPI と同じで、無ければそのまま動く。
# Opt in to RFastAPI route acceleration; without it, or if it is not installed, plain FastAPI is used.
if os.environ.get("ARUARU_RFASTAPI") == "1":
    os.environ.setdefault("RFASTAPI_NO_UPDATE", "1")  # this service is updated by update.sh only
    try:
        import rfastapi
    except ImportError:
        pass
    else:
        rfastapi.accelerate(app)
