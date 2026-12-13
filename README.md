# Pump Up the Jam Player

一个用 Rust 编写的 Windows 托盘与 macOS 菜单栏播放器。它会在随机时间弹出一段《Pump Up the Jam》，配上一本正经的中英文冷笑话字幕，播完自动消失。偶尔，你还会抽到 `germany.mp4` 彩蛋。

> 光比声音传播得快。所以你总是先看见比利时，然后才听见它。

视频和字幕均在本地读取。Windows 使用 Win32 与 Media Foundation（MFPlay），播放结束后退出独立播放进程。macOS 使用 AppKit 与 AVFoundation，在应用内释放播放器。两个平台共用 Rust 配置、随机调度、视频抽取和字幕逻辑。

## v1.1.0 下载与安装

[GitHub Releases](https://github.com/NeeoBrefarr/pump-up-the-jam/releases) 中的 v1.0.0 仅适用于 Windows。v1.1.0 的 macOS 支持处于待实机验证阶段，以下文件名为构建输出，不代表已经发布。

| 发行包后缀 | 平台 |
| --- | --- |
| `Windows-x64.zip` | Windows 10 / 11 x64 |
| `macOS-arm64.zip` | macOS 13+，Apple Silicon |
| `macOS-x64.zip` | macOS 13+，Intel |
| `macOS-Universal.zip` | macOS 13+，两类芯片通用 |

### macOS 快速开始

1. 完整解压，将 `Pump Up the Jam.app` 移入「应用程序」。构建包采用临时签名，没有 Developer ID 签名及 Apple 公证，Gatekeeper 可能阻止启动。请仅运行可信来源的应用，或自行从源码构建。
2. 打开应用，选择「立即测试」或「测试彩蛋视频」。点击「保存并后台潜伏」后，从顶部菜单栏的音符图标查看下次播放时间、更改设置或退出。应用不常驻 Dock。
3. 按 Esc 或双击视频提前关闭。启用「登录时启动」后，应用启动时直接进入菜单栏；系统可能要求在「系统设置 → 通用 → 登录项」中批准。
4. 配置保存在 `~/Library/Application Support/Pump Up the Jam/config.toml`，自定义 `quotes.json` 也放在此目录。可在该目录的 `movies/` 下放入同名视频覆盖内置资源，不要修改签名后的 `.app`。

### Windows 下载

在 [GitHub Releases](https://github.com/NeeoBrefarr/pump-up-the-jam/releases) 的 **Assets** 中选择 `Pump-Up-the-Jam-v*.zip`，完整解压后运行 `cunk-jam-daemon.exe`。如果已有旧版在运行，请先从系统托盘退出。

GitHub 自动生成的 `Source code` 压缩包和 `git clone` 只包含源码与文档，不含 EXE 或视频。若尚无发行包，可按下文从源码构建并[自行准备视频](movies/README.md)。

## 快速开始

需要 Windows 10 或 11，以及系统的 Media Foundation 和 H.264/AAC 解码支持。运行已编译的程序不需要安装 Rust。

1. 将程序和两个视频放在可写目录中，按下方结构摆放。直接从项目的 `target/release/` 运行时，可以使用项目根目录下已有的 `movies/`，不用复制视频。
2. 双击 `cunk-jam-daemon.exe` 打开设置。首次运行会在 EXE 旁生成 `config.toml`。
3. 想先看主视频，把彩蛋概率设为 `0`，点击「立即测试」。点击「测试彩蛋视频」可直接播放彩蛋，不受概率影响。测试使用当前输入，不会自动保存。
4. 调好间隔、时长和概率，点击「保存并后台潜伏」。设置窗口会隐藏，程序留在系统托盘。

```text
PumpUpTheJam/
├── cunk-jam-daemon.exe
├── movies/
│   ├── origin.mp4
│   └── germany.mp4
├── config.toml          # 首次运行自动生成
└── quotes.json          # 可选，自定义字幕
```

两个 MP4 也可以直接放在 EXE 旁，优先于 `movies/` 中的同名文件。保存并进入后台前，程序会检查两个视频是否都存在，即使彩蛋概率是 0% 或 100% 也一样。

## 播放与退出

| 操作 | 效果 |
| --- | --- |
| 按 `Esc` 或双击视频 | 提前关闭本次播放，后台模式下继续下一轮倒计时 |
| 双击托盘图标，或右键选择「设置…」 | 打开设置窗口 |
| 右键托盘图标 →「立即测试」 | 不等倒计时，按当前概率播放一次 |
| 右键托盘图标 →「退出」 | 停止播放并结束后台程序 |

播放窗口无边框、置顶，出现在鼠标所在屏幕的中央或四角。窗口按随附视频的 4:3 比例布局，通常占屏幕宽度的 45%。勾选「固定居中」可关闭随机位置。

**开会或共享屏幕前，建议从托盘退出。** 弹窗会播放声音，程序不会自动识别屏幕共享。进入后台后，关闭设置窗口不会停止定时播放。

若要直接进入托盘模式，在 EXE 所在目录运行：

```powershell
.\cunk-jam-daemon.exe --daemon
```

程序只允许一个托盘实例。已有实例时，再次双击 EXE 会打开现有实例的设置，而不是启动第二个定时器。

## 配置

推荐使用设置窗口修改。也可先从托盘退出，再用 UTF-8 编辑 EXE 同目录的 `config.toml`，重启后生效。

```toml
min_interval_minutes = 30
max_interval_minutes = 90
min_duration_sec = 20
max_duration_sec = 45
germany_percent = 3
centered = false
startup = false
language = "mixed"
```

| 配置项 | 说明 |
| --- | --- |
| `min_interval_minutes`、`max_interval_minutes` | 每次播放结束后随机等待的分钟数，范围 1～30000。首次进入后台也会先等待。 |
| `min_duration_sec`、`max_duration_sec` | 单次随机播放秒数，范围 20～86400。两项设为相同值即可固定时长。 |
| `germany_percent` | 彩蛋概率，整数 0～100。默认 3%，主视频概率为 97%。 |
| `centered` | `true` 固定居中，`false` 随机选择中央或四角。 |
| `startup` | 默认关闭。请通过界面勾选或取消「登录时启动」并保存，以同步当前用户的 Windows 启动项。仅编辑文件不会更新注册表。 |
| `language` | `"mixed"` 中英文随机混排，`"zh"` 仅中文，`"en"` 仅英文。 |

最小值不能大于最大值。登录启动使用当前用户的 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `CunkJamDaemon` 项。移动或删除 EXE 前，请先在设置里取消「登录时启动」并保存。

## 自定义字幕

内置 [12 组中英文字幕](src/quotes.json)，共 24 条。混合模式每次显示一种语言，不是中英双行对照。短句随机停留 3～6 秒，长句为 4.5～6 秒。每次播放独立洗牌，一轮内不重复抽取同一条目；有多条字幕时，换轮也会避开上一轮最后一条。

在 EXE 旁新建 UTF-8 编码的 `quotes.json`，内容为 JSON 字符串数组：

```json
[
  "光比声音传播得快。所以你总是先看见比利时，然后才听见它。",
  "Light travels faster than sound. That's why you can see Belgium before you hear it."
]
```

外部文件会**替换**内置字幕。想保留原有内容并扩充，请先复制 [src/quotes.json](src/quotes.json)，再追加新句子。下一次播放就会重新读取，无需重新编译。

语言筛选依据是句子中是否包含汉字。文件缺失、格式错误或筛选后没有可用句子时，程序会回退到对应语言的内置字幕。

## 从源码构建

### macOS 13+

安装 Rust stable 和 Xcode Command Line Tools，准备项目 `movies/` 中的两个视频。在仓库根目录执行：

```bash
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo test --locked
cargo run --release --locked
```

直接运行适合开发测试。要使用登录项，请打包并安装 `.app`。将原始 v1.0.0 发行 ZIP 放到 `dist/Pump-Up-the-Jam-v1.0.0.zip`，安装 Python 3.10+，再执行：

```bash
export MACOSX_DEPLOYMENT_TARGET=13.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --locked --release --target aarch64-apple-darwin
cargo build --locked --release --target x86_64-apple-darwin
python3 -I scripts/package.py macOS
```

打包脚本校验 v1.0.0 ZIP 的 SHA-256，仅复用两个 MP4，在 `dist/` 生成三个 macOS 包。Universal 使用 `lipo` 合并两种架构。实机验收时请分别检查首次运行、菜单栏重新打开、两段视频的画面和声音、20 秒自动关闭、Esc、双击、登录项开关和退出。

### 自动构建

[GitHub Actions](.github/workflows/release.yml) 在 PR、推送 main 或手动触发时测试并上传构建产物。推送与 Cargo 版本一致的 `vX.Y.Z` 标签时，双平台构建成功后额外创建含四个 ZIP 与 SHA-256 清单的 **Release 草稿**，需人工验收后发布。工作流依赖本仓库的 v1.0.0 附件，且需要允许标签任务写入 Releases。

### Windows

在 Windows 上安装稳定版 Rust 和对应的链接工具链。在项目根目录打开 PowerShell，先退出正在运行的旧版，避免 Windows 锁定 EXE，然后执行：

```powershell
cargo build --release --locked
.\target\release\cunk-jam-daemon.exe
```

Release 构建启用体积优化、LTO 和符号剥离。MP4 不打包进 EXE；分发时需要单独准备视频文件。

### 测试

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

完成 Release 构建并退出已有实例后，可在交互式 Windows 桌面运行端到端测试：

```powershell
powershell.exe -NoProfile -File .\tests\smoke.ps1
```

脚本会将标准名称的 Release 程序和两个视频复制到临时目录，实际弹窗并播放声音，检查主视频约 20 秒后自动退出、字幕窗口出现、彩蛋提前关闭、保存后隐藏驻留和退出。它不验证主观音画同步或硬件加速状态。

## 常见问题

- **双击新版却仍显示旧设置？** 从系统托盘退出旧实例，再启动目标 EXE。构建时遇到「拒绝访问（os error 5）」也先检查旧版是否仍在运行。
- **提示找不到视频？** 确认文件名为 `origin.mp4` 和 `germany.mp4`，没有重复扩展名。程序按 EXE 所在目录查找，不按终端当前目录查找。
- **有窗口但无法播放？** 先确认 Windows 自带播放器能打开两个文件。Windows N 版本可能需要安装 Media Feature Pack。
- **保存配置失败？** 将程序和视频移到当前用户有写入权限的目录，确保能在 EXE 旁创建和替换 `config.toml`。
