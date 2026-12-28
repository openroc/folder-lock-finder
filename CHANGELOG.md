# Changelog / 更新日志

## v0.1.3

### 中文

**一键生成停止占用进程的 PowerShell 脚本**

- 扫出占用进程后，顶部多了一个「生成停止脚本」按钮（没有可停的进程时是灰的）。
  点一下就把脚本生成出来、复制到剪贴板，并弹出一个窗口显示脚本全文。
- 脚本里分两组列出进程：「确认阻止删除的」和「可能阻止删除的」（目录无法精确判断，
  其中至少一个在阻止删除），注释用当前界面的语言。
- 脚本只调用 `Stop-Process` 停进程，不删除任何东西；内核、空闲进程和几个关键系统
  进程（csrss、lsass 等）永远不会被列进去。
- 运行前会先核对进程名，避免 PID 被别的程序占用后误杀；脚本里的提示文字用中文。
- 脚本不会停掉自己所在的那个 PowerShell（当前进程的 PID 会被跳过）。
- 弹出的窗口里可以改脚本，改完再点「复制脚本」重新复制。
- 版本号统一到 `0.1.3`。

### English

**One-click PowerShell script that stops the holding processes**

- Once the holding processes are known, the top bar has a **Generate stop
  script** button (greyed out when there is nothing to stop). One click builds
  the script, copies it to the clipboard and opens a window with the full text.
- The script lists the processes in two groups: the ones that are known to block
  the deletion, and the ones that may block it (a directory cannot be
  pinpointed, at least one of them blocks it). The comments follow the language
  of the interface.
- The script only calls `Stop-Process`; it never deletes anything. The kernel,
  the idle process and a few critical system processes (csrss, lsass, …) are
  never listed.
- The process name is checked before a process is stopped, so a recycled PID is
  not hit by mistake; the messages in the script are in English.
- The script never stops the PowerShell it runs in (its own process id is
  skipped).
- The script can be edited in the window and copied again with **Copy script**.
- Version bumped consistently to `0.1.3`.

## v0.1.2

### 中文

**支持 `theme.json` 自定义界面配色**

- 把 `theme.json` 放在 `folder-lock-finder.exe` 同目录即可改配色（解包即用、便携配置），
  支持 `accent`、`blocked`、`opened`、`clear` 四个键，值为 `#rrggbb`，缺键回退默认。
- 只从 exe 同目录读取，不看当前工作目录，也不读扫描目标里的 `theme.json`；只改颜色、
  不执行代码；限制 64 KiB，拒绝符号链接 / 重解析点。
- 文件有问题时回退默认颜色，并在窗口里显示中英文提示（切换语言时提示也会跟着变），
  程序照常启动。语言选择仍存在 `%APPDATA%\folder-lock-finder\language.txt`。
- 版本号统一到 `0.1.2`。

### English

**Custom interface colours via `theme.json`**

- Place `theme.json` next to `folder-lock-finder.exe` for portable, unpack-and-run
  theming. Keys `accent`, `blocked`, `opened` and `clear` take `#rrggbb` values;
  omitted keys keep their defaults.
- Only the file beside the executable is read: never the working directory and
  never a `theme.json` inside a folder being scanned. It only changes colours
  (no code execution), is capped at 64 KiB and refuses symlinks / reparse points.
- A broken file falls back to the default colours with a bilingual notice in the
  window (which follows the live language switch) instead of failing to start.
  The language preference still lives in `%APPDATA%\folder-lock-finder\language.txt`.
- Version bumped consistently to `0.1.2`.

## v0.1.1

### 中文

**界面中文字体换成 Noto Sans SC**

- 之前界面里的中文用的是**等线**（DengXian，Office 的默认字体），笔画偏细、小字号发虚，
  看起来不太舒服。
- 现在按 `Noto Sans SC → 微软雅黑 → 黑体 → 等线 → 宋体` 的顺序，挑系统里第一个可用的
  中文字体：装了 Noto Sans SC 的机器会用 Noto（现代黑体，最清爽），其它 Windows 机器
  默认落到微软雅黑。
- 中英混排的文字和加粗的标题也跟着换，标题不再发糊。

**README 换成最新界面的中英文截图**

- 中文段落和 English 段落各配了两张：扫描结果页（哪个进程占着文件）和空状态
  （把文件夹拖进来的提示）。
- 删掉了旧的 `Screenshot-flf.jpg`——那张还是等线字体的旧图。

其它

- 版本号统一到 `0.1.1`（`--version` 和资源管理器里的文件属性现在都显示 0.1.1）。
- 递归遍历改用 `symlink_metadata`，真正跳过目录联接（junction）和符号链接，不再
  因为跟随链接而扫到文件夹外面；目标本身就是链接时也只检查它本身，不展开。
- 没有权限访问的目标不会再被误列为「仅打开（不阻止删除）」。
- 目标路径去重按 Windows 的大小写不敏感规则比较；Restart Manager 在进程数量变化
  时会重试；界面清掉了切换扫描后残留的旧提示。
- 功能、判定原理、命令行用法都没有变化，还是 `folder-lock-finder.exe`（窗口）和
  `folder-lock-finder-cli.exe`（命令行）两个可执行文件，退出码约定也一样。
- 仍然只读，不删除任何东西。

### English

**A nicer Chinese font in the interface**

- The UI used to draw Chinese in **DengXian** (等线), the Office default: thin strokes
  and blurry at small sizes.
- It now takes the first available CJK font out of
  `Noto Sans SC → 微软雅黑 → 黑体 → 等线 → 宋体`. Machines with Noto Sans SC installed
  get the modern, crisp Noto; every other Windows box falls back to Microsoft YaHei.
- Mixed Chinese/Latin text and the bold headings use the same font now, so nothing
  looks blurry any more.

**Fresh screenshots in the README**

- Both the Chinese and the English section show the current interface: the scan result
  (which process holds the file) and the empty state (drop a folder in here).
- The old `Screenshot-flf.jpg`, still rendered with the previous font, is gone.

Other fixes

- The version is consistently `0.1.1` now (`--version` and the Windows file
  properties both report 0.1.1).
- The recursive walk uses `symlink_metadata` so junctions and symlinks are really
  skipped instead of being followed outside the target tree; a reparse point passed
  as the target itself is probed but not expanded.
- A target that could not be opened due to access denied is no longer listed as
  "Open only (does not block deletion)".
- Target deduplication is case-insensitive like Windows paths, Restart Manager
  retries when the process list grows, and starting a new scan clears stale notices.

Everything else is unchanged: the same detection logic, the same command line interface,
still the two executables `folder-lock-finder.exe` (window) and
`folder-lock-finder-cli.exe` (console), with the same exit codes. The tool only reads;
it never deletes anything.

## v0.1.0

首次发布 / First release.

- 把删不掉的文件夹拖进窗口，告诉你**是哪个进程占着它**。
- 两层判定：用 `DELETE` 权限打开路径（`ERROR_SHARING_VIOLATION` 才是真被锁住），再用
  Restart Manager（文件）和 `NtQueryInformationFile`（目录）找出占用的进程。
- 界面支持中文和英文，拖入时窗口会亮起边框，可以一次拖多个文件夹。
- 命令行版 `folder-lock-finder-cli.exe`，用退出码 `0 / 1 / 2` 表示「没被占用 / 有被占用 /
  参数写错」，方便写进脚本。
- 自带图标（代码生成，改设计只需编辑 `tools/make_icon.py`）。

- Drop a folder you cannot delete onto the window and find out **which process is
  holding it**.
- Two layers: every path is opened with `DELETE` access (only `ERROR_SHARING_VIOLATION`
  means it is really locked), then the holders are attributed with the Restart Manager
  (files) and `NtQueryInformationFile` (directories).
- Chinese and English interface, the window lights up while you drag, several folders
  at once are fine.
- `folder-lock-finder-cli.exe` for scripts: exit code `0 / 1 / 2` means "nothing blocked /
  something blocked / bad arguments".
- Icon is generated from code (edit `tools/make_icon.py` to redesign it).
