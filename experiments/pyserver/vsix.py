"""VS Code 拡張(.vsix)をメモリ上で作る。バイナリはリポジトリに置かない。 / Build the .vsix in memory."""
import io
import json
import zipfile
from pathlib import Path

SOURCE = Path(__file__).parent / "vscode"
FILES = ("package.json", "extension.js", "checker.js", "rules.json")


def build():
    meta = json.loads((SOURCE / "package.json").read_text(encoding="utf-8"))
    manifest = (
        '<?xml version="1.0" encoding="utf-8"?><PackageManifest Version="2.0.0" '
        'xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011"><Metadata>'
        '<Identity Language="en-US" Id="%s" Version="%s" Publisher="%s"/><DisplayName>%s</DisplayName>'
        '<Description>aruaru-llm</Description><Properties><Property Id="Microsoft.VisualStudio.Code.Engine" '
        'Value="%s"/></Properties></Metadata><Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/>'
        '</Installation><Dependencies/><Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" '
        'Path="extension/package.json" Addressable="true"/></Assets></PackageManifest>'
    ) % (meta["name"], meta["version"], meta["publisher"], meta["displayName"], meta["engines"]["vscode"])
    types = ('<?xml version="1.0" encoding="utf-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/'
             'content-types"><Default Extension="json" ContentType="application/json"/>'
             '<Default Extension="js" ContentType="application/javascript"/>'
             '<Default Extension="vsixmanifest" ContentType="text/xml"/></Types>')
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", types)
        z.writestr("extension.vsixmanifest", manifest)
        for name in FILES:
            z.write(SOURCE / name, "extension/" + name)
    return data.getvalue()


INSTALLER = "\r\n".join([
    "@echo off", "chcp 65001 >nul",
    "where code >nul 2>&1 || (echo VS Code がありません / VS Code is not installed & pause & exit /b 1)",
    'curl -fsS -o "%TEMP%\\aruaru-llm.vsix" https://runo.tokyo/download/aruaru-llm.vsix || (pause & exit /b 1)',
    'call code --install-extension "%TEMP%\\aruaru-llm.vsix" --force', "pause", ""])
