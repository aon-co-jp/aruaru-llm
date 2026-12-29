# Windows インストーラー(要約)

- `aruaru-llm.iss` は [Inno Setup](https://jrsoftware.org/isinfo.php) のスクリプト。
- [aruaru-llm-installer.exe](aruaru-llm-installer.exe) はこのフォルダに直接コミット(利用者の指示)。
- CPU版とGPU版(open-cuda Vulkan/DirectX)を同梱。GPUはタスク `installgpu`(既定は未チェック)。
- 自動では更新されない(手動で再ビルド)。最新: https://github.com/aon-co-jp/aruaru-llm/releases/latest
