# folder-lock-finder

Windows 小工具：把删不掉的文件夹拖进窗口，它会告诉你**是哪个进程占着它**。

![中文界面：被占用的文件和占用它的进程](screenshots/ui-zh.png)

界面支持**中文和英文**，右上角的 `EN` / `中` 按钮可以随时切换，选择会被记住
（存在 `%APPDATA%\folder-lock-finder\language.txt`）。

## 使用

```
cargo run --release
```

1. 把删不掉的文件夹拖到窗口里（**可以一次拖入多个文件夹**，拖动时窗口会亮起边框）；
2. 窗口会列出所有被占用的路径，以及占用它们的进程名、PID 和程序路径；
3. 点右上角「复制结果」可以把整份报告复制到剪贴板；
4. 点「生成停止脚本」会生成一个停掉这些进程的 PowerShell 脚本，复制到剪贴板，
   并弹窗显示脚本全文（详见下面）。

也可以点「选择文件夹…」手动挑选目录，弹出的对话框同样支持多选。

界面分三块：顶部是操作按钮（左「选择文件夹…」，右「复制结果」「生成停止脚本」
「重新扫描」），底部是「已检查 N 个路径」等状态信息，中间的内容区先是目标文件夹
的标签，再是扫描结果——被占用的路径排在前面，仅打开但不阻止删除的路径单列在下面。

![把文件夹拖进窗口](screenshots/ui-empty-zh.png)

## 命令行

程序有两个可执行文件：

- `folder-lock-finder.exe`——窗口版（也是默认的那个）。不带参数时打开窗口。
- `folder-lock-finder-cli.exe`——命令行版，只有 600 KB 左右，不带图形库。

两者都接受同样的参数：

```
folder-lock-finder-cli C:\some\folder C:\another
```

```
用法
  <路径...>          要检查的路径，可以有多个
  --lang zh|en      报告的语言（zh 或 en）
  -q, --quiet       只输出被占用的路径
  -h, --help        显示这个帮助
  -V, --version     显示版本号
```

报告是纯文本，格式和「复制结果」一样：

```
目标: C:\some\folder

[阻塞删除] C:\some\folder\app.asar
  - MiniMax Code.exe (PID 18944)
    S:\win-apps\MiniMax Code\MiniMax Code.exe

已检查 184 个路径 · 1 个路径被占用，无法删除
```

**退出码**：`0` 表示没有路径被占用，`1` 表示有路径被占用，`2` 表示命令行参数写错。
这样就能在脚本里判断：

```
folder-lock-finder-cli C:\some\folder || echo "有东西占着这个目录"
```

写脚本请用 `folder-lock-finder-cli.exe`：它是控制台程序，`cmd.exe` 会等它结束并
拿到退出码；而窗口版没有控制台，`cmd.exe` 不会等它。

`--lang` 只对这一次调用生效，不会改掉界面里保存的语言；窗口版不带路径时，它会
让窗口用另一种语言打开。

## 判定原理

工具分两层判断，两者都用实测验证过：

**第一层：是否真的被锁住。** 用 `DELETE` 权限去打开该路径——这正是 `DeleteFileW` /
`RemoveDirectoryW` 内部的共享检查：

- 返回 `ERROR_SHARING_VIOLATION`（32）→ 确实有进程挡着，删不掉；
- 返回 `ERROR_ACCESS_DENIED`（5）→ 是权限不够，不是被占用，单独统计；
- 打开成功 → 现在可以删。

**第二层：是谁占的。**

- **文件**：用 Restart Manager（`RmGetList`）。它给出的正是真正阻止删除的那些进程，
  不会把「只是打开着、但允许删除」的进程算进来。
- **文件夹**：Restart Manager 不支持目录，这时退回 `NtQueryInformationFile`
  （`FileProcessIdsUsingFileInformation`）列出所有打开着该目录的进程。这个列表是
  超集，里面可能混着不阻止删除的进程，界面里会标明「其中至少一个阻止了删除」。

常见情形是某个 shell（cmd / PowerShell / Python）的**当前工作目录**就在该文件夹里，
这时文件夹本身删不掉——目录句柄会被占用。

## 生成停止脚本

查到什么占着目录之后，点顶部的「生成停止脚本」，程序会生成一个 PowerShell 脚本，
**复制到剪贴板**，并弹出一个窗口显示脚本全文：

```powershell
# 由 folder-lock-finder 生成
# 停止占用这些路径的进程
# 如果需要管理员权限，请以管理员身份运行
# 警告：脚本会强制结束列出的进程，未保存的工作会丢失。
# 脚本只停止进程，不会删除任何文件。

$ErrorActionPreference = 'Continue'

# 目标路径：
#   C:\some\folder

# 确认阻止删除的进程：
$blockers = @(
    @{ Id = 18944; Name = 'MiniMax Code.exe' }
)

# 可能阻止删除的进程（目录无法精确判断，其中至少一个在阻止删除）：
$possible = @(
    @{ Id = 20136; Name = 'cmd.exe' }
)

foreach ($t in ($blockers + $possible)) {
    if ($t.Id -eq $PID) { continue }
    $p = Get-Process -Id $t.Id -ErrorAction SilentlyContinue
    if ($null -eq $p) { continue }
    if ($t.Name -and ($p.ProcessName -ne ($t.Name -replace '\.exe$', ''))) {
        Write-Warning ("PID {0} 现在是 {1}，已跳过" -f $t.Id, $p.ProcessName)
        continue
    }
    Stop-Process -Id $t.Id -Force -ErrorAction SilentlyContinue
    Write-Host ("-> " + $t.Name)
}
```

- **脚本只停进程，不删任何东西**，和工具本身一样只读。删不掉的文件还得自己动手删。
- 进程分两组：「确认阻止删除的」和「可能阻止删除的」。后者来自目录句柄的查询，
  是个超集，里面可能有并不阻止删除的进程（比如只是路过看一眼的）——脚本里分开
  标注，运行时可以先把不想要的注释掉。
- 停之前会核对进程名：PID 已经被别的程序占用时会跳过，不会误杀。
- 内核、空闲进程和几个关键系统进程（csrss、lsass 等）不会被写进脚本。
- 脚本里的注释和提示跟随界面语言（中文界面生成中文脚本，英文界面生成英文脚本）。
- 需要管理员权限才能停的进程，请以管理员身份运行 PowerShell 再执行脚本。
- 弹出的窗口里可以改脚本，改完点「复制脚本」重新复制；脚本框可以上下滚动，
  窗口可以拖动和缩放。

## 主题（theme.json）

把 `theme.json` 放在 `folder-lock-finder.exe` 同目录即可改界面配色（便携配置，解包即用）：

```json
{
  "accent": "#ff0000",
  "blocked": "#00cc00",
  "opened": "#112233",
  "clear": "#00ff00"
}
```

- 四个键都可以只写其中几个，省略的键用默认颜色；颜色格式是 `#rrggbb`。
- **只读取 exe 同目录这一处**：当前工作目录、以及拖进窗口扫描的文件夹里的 `theme.json`
  都不会被当作配置，启动方式或扫描目标变了也不会影响配色。
- 只改颜色、不执行任何代码；文件上限 64 KiB，符号链接 / 重解析点会被拒绝。
- 文件有问题（JSON 语法错、颜色值不对、文件过大等）时回退到默认颜色，并在窗口里
  显示中英文提示，不会阻止程序启动。
- 语言选择仍然记在 `%APPDATA%\folder-lock-finder\language.txt`，不放进 `theme.json`。

## 其他

- 扫描在后台线程进行，多个目标会一次扫完，大目录不会卡住界面。
- 多个目标一起拖进来时，若其中一个已经包含另一个（比如同时拖了文件夹和它里面的
  文件），只会算一次，不会重复报告。
- 递归深度上限 16 层、最多检查 5 万个路径；超出会提示。
- 只读，不删除任何东西。
- 未以管理员身份运行时底部状态栏会出现「以管理员身份重新启动」，用于查看其他用户或
  系统进程的占用情况。
- 发版打包：运行 `powershell -ExecutionPolicy Bypass -File tools\make_release.ps1`，
  会在 `dist\` 生成便携 zip（含两个 exe、说明文档、配色样例和 `SHA256SUMS.txt`）。

## 图标

图标是代码生成的，改设计只要编辑 `tools/make_icon.py` 后重新运行：

```
python tools/make_icon.py
```

会重新生成 `assets/icon.png`（预览）、`assets/icon.ico`（嵌入 exe）和
`assets/icon.rgba`（运行时窗口图标用的原始像素）。需要 Pillow。

`build.rs` 用 `winres` 把图标和版本信息写进 exe，所以资源管理器、任务栏、
Alt+Tab 里显示的都是这个图标。

## English

A small Windows tool that tells you **which process is holding a folder** you
cannot delete. The interface speaks Chinese and English — switch with the
`EN` / `中` button in the top right corner.

![The English interface: the locked file and the process holding it](screenshots/ui-en.png)

- Drop one or several folders onto the window, or pick them with
  **Choose folders…**.
- Every path that is locked is listed with the processes that hold it: name,
  PID and the path of the program.
- **Copy report** puts the whole report on the clipboard, in the language you
  picked.
- Paths that are merely open (and do not block deletion) are listed separately.
- The tool only reads; it never deletes anything.

### Generating a stop script

Once the holding processes are known, **Generate stop script** in the top bar
builds a PowerShell script, **copies it to the clipboard** and opens a window
with the full text:

```powershell
# Generated by folder-lock-finder
# Stops the processes holding these paths
# Run it as administrator if administrator rights are needed
# Warning: the script force-stops the listed processes, so unsaved work is lost.
# The script only stops processes, it does not delete anything.

$ErrorActionPreference = 'Continue'

# Target paths:
#   C:\some\folder

# Processes that are known to block the deletion:
$blockers = @(
    @{ Id = 18944; Name = 'MiniMax Code.exe' }
)

# Processes that may block the deletion (a directory cannot be pinpointed, at least one of them blocks it):
$possible = @(
    @{ Id = 20136; Name = 'cmd.exe' }
)

foreach ($t in ($blockers + $possible)) {
    if ($t.Id -eq $PID) { continue }
    $p = Get-Process -Id $t.Id -ErrorAction SilentlyContinue
    if ($null -eq $p) { continue }
    if ($t.Name -and ($p.ProcessName -ne ($t.Name -replace '\.exe$', ''))) {
        Write-Warning ("PID {0} is now {1}, skipped" -f $t.Id, $p.ProcessName)
        continue
    }
    Stop-Process -Id $t.Id -Force -ErrorAction SilentlyContinue
    Write-Host ("-> " + $t.Name)
}
```

- The script **only stops processes, it deletes nothing** — just like the tool
  itself. You still have to delete the files yourself.
- The processes are listed in two groups: the ones that are known to block the
  deletion, and the ones that may block it. The second group comes from the
  directory handle query and is a superset, so it may contain processes that do
  not block anything (comment them out if you do not want them stopped).
- The process name is checked before a process is stopped, so a recycled PID is
  not hit by mistake.
- The kernel, the idle process and a few critical system processes (csrss,
  lsass, …) are never put into the script.
- The comments and the messages in the script follow the language of the
  interface.
- Run the script from an elevated PowerShell when administrator rights are
  needed.
- The script can be edited in the window and copied again with **Copy script**.
  The script box scrolls, and the window can be moved and resized.

![Drop a folder onto the window](screenshots/ui-empty-en.png)

There is a command line mode as well, in a second executable:

```
folder-lock-finder-cli C:\some\folder C:\another   # check and print the report
folder-lock-finder-cli --lang en C:\some\folder   # report in English
folder-lock-finder-cli -q C:\some\folder          # only the blocked paths
```

The exit code is `0` when nothing is blocked, `1` when something is, and `2`
when the arguments are wrong. Use the `-cli` executable in scripts: it is a
console program, so `cmd.exe` waits for it, while the windowed one has no
console and is not waited for.


How it decides: it opens every path with `DELETE` access, which is the same
sharing check `DeleteFileW` performs. `ERROR_SHARING_VIOLATION` means
something really blocks the deletion; `ERROR_ACCESS_DENIED` only means
permissions are missing. Files are then attributed with the Restart Manager,
directories with `NtQueryInformationFile`.

## Theme (`theme.json`)

Put `theme.json` next to `folder-lock-finder.exe` to change the interface
colours (portable config, unpack-and-run):

```json
{
  "accent": "#ff0000",
  "blocked": "#00cc00",
  "opened": "#112233",
  "clear": "#00ff00"
}
```

- All four keys are optional; omitted ones keep their defaults. Values are
  `#rrggbb`.
- **Only the file beside the executable is read.** `theme.json` in the current
  working directory or inside a folder you drop in for scanning is never
  treated as configuration, so launch method and scan targets cannot change it.
- It only changes colours — no code is executed. Files over 64 KiB and
  symlinks / reparse points are refused.
- A broken file (bad JSON, invalid colour, too large, …) falls back to the
  default colours and shows a bilingual notice in the window; the app still
  starts.
- The language choice still lives in `%APPDATA%\folder-lock-finder\language.txt`,
  not in `theme.json`.

To build the portable release zip in `dist\`, run
`powershell -ExecutionPolicy Bypass -File tools\make_release.ps1`.

