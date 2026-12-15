# 工具箱任务追踪清单（TASK_TRACKER）

> 来源：`docx/工具箱开发分工.md`（任务编号、任务名、归属、产出/验收的**唯一来源**）、`docx/工具箱方案讨论.md`（背景与模块定位）、`docx/工具箱分工.md`（归属理由）。
> 本文件只做机械汇总，不改原文档、不改任何代码或配置。
> 状态标记：`- [ ]` 未开始；`- [x]` 已完成（手动修改，并在行尾追加证据位置）。

## 1. 使用方式

1. 任务编号与任务名直接摘自 `docx/工具箱开发分工.md` 第 4~13 章各阶段表格，不增不减、不改写。
2. 归属沿用原文标记：WSL（纯逻辑与前端）、Windows（真机原生能力）、双（WSL 定义契约，Windows 接真实实现）。
3. AI 主模型按 `docx/工具箱开发分工.md` §1「按模块模型分配」映射，细则见第 2 节。
4. 完成一项后把 `- [ ]` 改为 `- [x]`，并在该行末尾追加证据位置（测试输出、PR 号或实机截图路径）。

## 2. AI 主模型映射规则

| 模块 | 主模型 | 辅助模型 |
|---|---|---|
| 0 环境与范围 | Hy4 flash | sensenova 写清单 |
| 1 工程骨架 | deepseek-v4.1-flash-1214 | sensenova 铺样板，Hy4 跑 MSVC 构建 |
| 2 Core 最小闭环 | deepseek-v4.1-flash-1214 | sensenova 生成 DTO 和测试夹具，Hy4 接 Tauri IPC |
| 3 进程监督 | deepseek（状态机）/ Hy4（Job Object） | sensenova 写进程测试夹具 |
| 4 主窗口与热键 | Hy4 flash | sensenova 做 UI 初稿，deepseek 写前端状态 |
| 5 Snow Shot | Hy4 flash（截图、OCR 真机）/ deepseek（契约与 egui 状态机） | sensenova 做测试图和文档 |
| 6 Filee | deepseek（路由、JobQueue）/ Hy4（引擎发现与 spawn） | sensenova 做 UI 和简单测试 |
| 7 MFT 搜索 | deepseek（纯算法）/ Hy4（MFT/USN 真机 spike） | sensenova 写基准脚本 |
| 8 WASM 沙箱 | deepseek（WIT、host proxy、guest 测试） | Hy4 做 Windows 路径攻击测试，sensenova 做模板 |
| 9 打包与稳定性 | Hy4 flash | sensenova 做清单和脚本，deepseek 做配置迁移 |

逐项展开细则：

- 模块 3：`3.1`~`3.3`（ProcessSpec、重启退避、进程事件）为 WSL 纯逻辑，主模型 deepseek；`3.4`~`3.9` 为 Windows 原生，主模型 Hy4。
- 模块 5：WSL 归属项（`5.1.1`、`5.1.2`、`5.2.1`、`5.2.2`、`5.2.4`、`5.2.5`、`5.3.1`~`5.3.3`）主模型 deepseek；其余 Windows 归属项主模型 Hy4。
- 模块 6：WSL 归属项（`6.1.1`~`6.1.7`、`6.3.1`、`6.3.4`、`6.3.7`）主模型 deepseek；Windows 归属项主模型 Hy4。
- 模块 7：WSL 归属项（`7.2`~`7.6`）主模型 deepseek；Windows 归属项主模型 Hy4。
- 归属为「双」的项：deepseek 定义契约，Hy4 接真实实现并出证据。
- 升级规则：同一问题连续两次失败才升级；MiniMax-M4 只做高风险终审（零残留、WASM capability、MFT 提权、WebView2 生命周期、OCR 许可证）。

## 3. 按阶段检查清单

### 0. 环境与范围

- [ ] **0.1** 冻结 MVP 范围 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：只做热键、主窗口、截图、OCR、一条文件转换链、进程零残留
- [ ] **0.2** 明确不做项 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：MFT、WASM、滚动截图、GPU OCR、高级标注、自动更新均排除
- [ ] **0.3** 安装 Windows Rust/MSVC 工具链 · 归属 Windows · 主模型 Hy4 flash
  - 验收：`cargo build --target x86_64-pc-windows-msvc` 通过
- [ ] **0.4** 安装 WSL Rust 工具链 · 归属 WSL · 主模型 Hy4 flash
  - 验收：`cargo test` 在 WSL 通过
- [ ] **0.5** 配置 WSL 编译目录 · 归属 WSL · 主模型 Hy4 flash
  - 验收：`CARGO_TARGET_DIR` 位于 WSL ext4，不使用 `/mnt/d`
- [ ] **0.6** 验证前端工具链 · 归属 WSL · 主模型 Hy4 flash
  - 验收：`vite build` 通过
- [ ] **0.7** 确认 WebView2 与系统版本 · 归属 Windows · 主模型 Hy4 flash
  - 验收：记录 WebView2 版本、Win10 补丁版本和支持风险
- [ ] **0.8** 建立目录与仓库结构 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：只创建当前有代码的 crate，不提前铺空壳

### 1. 工程骨架

- [ ] **1.1** 建立 Tauri 2 应用壳 · 归属 Windows · 主模型 deepseek-v4.1-flash-1214
  - 验收：应用可启动、隐藏、退出
- [ ] **1.2** 建立 Vite 前端项目 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：页面可构建、可热更新
- [ ] **1.3** 建立基础配置目录 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：用户配置路径解析可单测
- [ ] **1.4** 建立错误类型 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：Core 对外错误为 typed error
- [ ] **1.5** 建立日志 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：`tracing` 初始化，日志写入本地文件
- [ ] **1.6** 建立 Cargo workspace · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：`cargo test` 与 `cargo clippy` 可运行
- [ ] **1.7** 建立双 CI · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：Linux 跑纯逻辑，Windows 跑 MSVC 集成测试
- [ ] **1.8** 建立最小 crate 边界 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：`core-model`、`core-runtime`、`desktop`、`snowshot`、`filee`

### 2. Core 最小闭环

- [ ] **2.1** 定义 `ToolManifest` · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：`tools.toml` 可解析为强类型
- [ ] **2.2** manifest 单测 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：缺字段、未知 execution、重复 id 均报错
- [ ] **2.3** 定义 IPC 请求/响应类型 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：前后端共享类型契约
- [ ] **2.4** 实现 Tool Registry · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：按 id 和 trigger 查工具，单测覆盖
- [ ] **2.5** 实现 `dispatch_batch` 纯路由 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：一次请求可批量分发多个 tool call
- [ ] **2.6** 实现并发 in-flight 表 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：每请求含 id、超时、取消句柄
- [ ] **2.7** 接 Tauri command · 归属 Windows · 主模型 deepseek-v4.1-flash-1214
  - 验收：前端可调用 `dispatch_batch`
- [ ] **2.8** 接 `Channel<&[u8]>` · 归属 Windows · 主模型 deepseek-v4.1-flash-1214
  - 验收：图像字节或日志流可回传前端
- [ ] **2.9** 添加取消协议 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：前端取消传播到具体 handler
- [ ] **2.10** 核心错误映射 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：内部错误转稳定 IPC 错误码

### 3. 进程监督与零残留

- [ ] **3.1** 定义 `ProcessSpec` · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：命令、参数、工作目录、超时、环境变量可描述
- [ ] **3.2** 实现重启/退避状态机 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：OneForOne 与指数退避可单测
- [ ] **3.3** 实现进程状态事件 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：started、stdout、stderr、exited、timeout
- [ ] **3.4** 接 `processkit` · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：可 spawn 外部命令并捕获输出
- [ ] **3.5** 接 Job Object · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：子进程与孙进程进入同一 Job
- [ ] **3.6** 实现 kill-on-drop · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：Core 主动退出后子进程树全部消失
- [ ] **3.7** 实现超时清理 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：超时后杀整棵树
- [ ] **3.8** 写零残留集成测试 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：测试程序派生子进程，Core 退出后两者均消失
- [ ] **3.9** 配置 panic 策略 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：Core abort，外部工具保留 unwind

### 4. 主窗口、热键与前端交互

- [ ] **4.1** 主窗口 UI 框架 · 归属 WSL · 主模型 Hy4 flash
  - 验收：输入框、工具列表、结果区
- [ ] **4.2** 键盘导航 · 归属 WSL · 主模型 Hy4 flash
  - 验收：上下选择、Enter 执行、Esc 隐藏
- [ ] **4.3** 工具状态展示 · 归属 WSL · 主模型 Hy4 flash
  - 验收：loading、success、error 三态
- [ ] **4.4** 前端 IPC client · 归属 WSL · 主模型 Hy4 flash
  - 验收：封装 `dispatch_batch` 和 channel 订阅
- [ ] **4.5** 全局热键注册 · 归属 Windows · 主模型 Hy4 flash
  - 验收：`global-hotkey` 在 Win32 消息循环线程创建
- [ ] **4.6** 热键唤起窗口 · 归属 Windows · 主模型 Hy4 flash
  - 验收：按热键显示或隐藏主窗口
- [ ] **4.7** 热键事件转队列 · 归属 Windows · 主模型 Hy4 flash
  - 验收：消息循环只投递事件，不执行业务逻辑
- [ ] **4.8** WebView2 生命周期 · 归属 Windows · 主模型 Hy4 flash
  - 验收：先做隐藏保留策略
- [ ] **4.9** DPI 基础适配 · 归属 Windows · 主模型 Hy4 flash
  - 验收：不同缩放下布局不崩

### 5. Snow Shot 垂直切片

- [ ] **5.1.1** 定义 `ScreenshotProvider` trait · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：输出统一 `RgbaImage` 或字节结构
- [ ] **5.1.2** 写 mock provider · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：用固定图片跑通后续链路
- [ ] **5.1.3** 实现 `WincropProvider` · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：可截取全屏
- [ ] **5.1.4** 实现框选覆盖层 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：全屏透明窗口，鼠标拖拽选区
- [ ] **5.1.5** 实现矩形截图 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：热键到框选到图片字节返回
- [ ] **5.1.6** 处理多显示器坐标 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：负坐标和不同 DPI 显示器不错位
- [ ] **5.1.7** 截图到剪贴板 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：截图结果可复制
- [ ] **5.1.8** 截图到文件 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：保存到临时目录或用户指定目录
- [ ] **5.1.9** 采集失败兜底 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：失败有明确错误，Core 不崩
- [ ] **5.2.1** 定义 OCR 输入输出契约 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：image bytes 到 text、boxes、confidence
- [ ] **5.2.2** OCR worker 接口 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：可 mock，可替换真实实现
- [ ] **5.2.3** 接入 `simd-paddle-ocr-rs` CPU 路径 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：来自 Snow Shot 子模块，先用本地路径验证
- [ ] **5.2.4** 固定测试图单测 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：至少中文、英文、混排三张图
- [ ] **5.2.5** OCR 结果展示 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：前端显示文本与置信度
- [ ] **5.2.6** OCR 结果复制 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：文本写入剪贴板
- [ ] **5.2.7** OCR 超时与取消 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：慢任务可取消且不卡主窗口
- [ ] **5.2.8** OCR 真机基准 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：固定图片和机器，记录 P50/P95
- [ ] **5.3.1** 标注工具状态机 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：当前工具、颜色、线宽、选中对象
- [ ] **5.3.2** 撤销/重做栈 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：覆盖连续撤销、重做、清空
- [ ] **5.3.3** 命中测试 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：点击可选中已有标注
- [ ] **5.3.4** egui 标注窗口 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：截图后打开标注窗口
- [ ] **5.3.5** 矩形工具 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：可画矩形
- [ ] **5.3.6** 箭头工具 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：可画箭头
- [ ] **5.3.7** 文本工具 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：可添加文字
- [ ] **5.3.8** 马赛克工具 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：可局部打码
- [ ] **5.3.9** 导出标注结果 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：导出为图片字节并记录格式
- [ ] **5.3.10** 4K 交互验证 · 归属 Windows · 主模型 Hy4 flash / deepseek
  - 验收：验证五个工具的帧率和手感

### 6. Filee 最小转换链路

- [ ] **6.1.1** 定义转换图模型 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：format node、edge、engine cost
- [ ] **6.1.2** 实现 Dijkstra 路由 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：最短转换链可单测
- [ ] **6.1.3** 加三跳上限 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：超过三跳返回不可达
- [ ] **6.1.4** 引擎优先级打破平局 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：同成本路径选择稳定
- [ ] **6.1.5** 定义 `EngineCapability` · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：声明引擎支持的输入输出格式
- [ ] **6.1.6** 实现 JobQueue · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：队列、并发上限、取消、失败传播
- [ ] **6.1.7** 产物校验 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：输出存在、非空、扩展名正确
- [ ] **6.2.1** PATH 扫描 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：找到 PATH 中的 ffmpeg 和 pandoc
- [ ] **6.2.2** Scoop 扫描 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：找到 scoop shims
- [ ] **6.2.3** Program Files 扫描 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：找到常见安装路径
- [ ] **6.2.4** 引擎版本探测 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：`ffmpeg -version`、`pandoc --version`
- [ ] **6.2.5** 缺失引擎提示 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：UI 明确告诉用户缺什么
- [ ] **6.2.6** 引擎缓存 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：启动时不重复全盘扫描
- [ ] **6.3.1** 定义 CLI adapter trait · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：输入、输出、参数、进度解析统一
- [ ] **6.3.2** FFmpeg 图片转换 adapter · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：图片格式 A 到 B 跑通
- [ ] **6.3.3** Pandoc 文档转 Markdown adapter · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：docx、md、html 一条链跑通
- [ ] **6.3.4** 进度解析 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：从 stderr 提取百分比
- [ ] **6.3.5** 取消转换 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：取消后杀子进程树
- [ ] **6.3.6** 零残留测试 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：Core 退出后 FFmpeg 或 Pandoc 无残留
- [ ] **6.3.7** 转换 UI · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：输入路径、目标格式、输出路径、进度

### 7. 后续专题：文件搜索与 MFT 索引

- [ ] **7.1** 目录遍历降级版 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：指定目录建索引并可搜索
- [ ] **7.2** 搜索 UI · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：输入查询、结果列表、回车打开
- [ ] **7.3** 搜索结果高亮 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：匹配片段高亮
- [ ] **7.4** 路径回溯模型 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：file id、parent id、path 关系可单测
- [ ] **7.5** StringArena · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：文件名存储与查询可单测
- [ ] **7.6** 模糊搜索算法 · 归属 WSL · 主模型 deepseek-v4.1-flash-1214
  - 验收：P50 与 P99 基准
- [ ] **7.7** `ntfs-reader` MFT 解析 spike · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：能读取本机 `$MFT`
- [ ] **7.8** 权限模型 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：明确是否需要管理员及失败提示
- [ ] **7.9** 提权 helper · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：独立 helper，不把管理员权限塞进 Core
- [ ] **7.10** USN Journal 游标 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：增量读取 create、delete、rename
- [ ] **7.11** 非 NTFS 回退 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：exFAT 和 ReFS 标注降级模式
- [ ] **7.12** 索引进程隔离 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：索引进程崩溃不影响 Core
- [ ] **7.13** 真实性能基准 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：建索耗时、内存、搜索 P50/P99
- [ ] **7.14** 稳定性测试 · 归属 Windows · 主模型 deepseek / Hy4
  - 验收：连续运行、休眠唤醒、磁盘变动

### 8. 第二阶段：WASM 插件沙箱

- [ ] **8.1** 定义 WIT 接口 · 归属 WSL · 主模型 deepseek
  - 验收：插件只暴露纯能力调用
- [ ] **8.2** 定义 capability 模型 · 归属 WSL · 主模型 deepseek
  - 验收：文件、剪贴板、网络分别授权
- [ ] **8.3** wasmtime Engine 配置 · 归属 WSL · 主模型 deepseek
  - 验收：不开放通用 WASI
- [ ] **8.4** Host capability proxy · 归属 WSL · 主模型 deepseek
  - 验收：guest 不直接拿系统资源
- [ ] **8.5** 示例插件 · 归属 WSL · 主模型 deepseek
  - 验收：一个纯文本处理插件跑通
- [ ] **8.6** capability 拒绝测试 · 归属 WSL · 主模型 deepseek
  - 验收：未授权调用被拒绝
- [ ] **8.7** Windows 路径攻击测试 · 归属 Windows · 主模型 deepseek
  - 验收：盘符、UNC、设备名、`C:foo` 绕过
- [ ] **8.8** 插件超时与崩溃恢复 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：插件死亡不影响 Core
- [ ] **8.9** 插件 manifest 接入 · 归属 WSL · 主模型 deepseek
  - 验收：`execution = "wasm"` 可识别
- [ ] **8.10** 插件模板仓库 · 归属 WSL · 主模型 deepseek
  - 验收：最小 guest 项目模板

### 9. 打包、稳定性与发布

- [ ] **9.1** NSIS 安装包 · 归属 Windows · 主模型 Hy4 flash
  - 验收：可安装、可卸载
- [ ] **9.2** 开机自启 · 归属 Windows · 主模型 Hy4 flash
  - 验收：用户可开关
- [ ] **9.3** 托盘图标 · 归属 Windows · 主模型 Hy4 flash
  - 验收：显示、退出、重新唤起
- [ ] **9.4** 版本信息 · 归属 WSL · 主模型 Hy4 flash
  - 验收：前端与 Rust 版本一致
- [ ] **9.5** 崩溃日志 · 归属 Windows · 主模型 Hy4 flash
  - 验收：崩溃后可找到日志
- [ ] **9.6** 权限提示 · 归属 Windows · 主模型 Hy4 flash
  - 验收：提权 helper 不静默弹窗
- [ ] **9.7** 用户配置迁移 · 归属 WSL · 主模型 Hy4 flash
  - 验收：配置结构变化不炸
- [ ] **9.8** 性能面板 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：显示搜索、截图、OCR、IPC 指标
- [ ] **9.9** 发布检查清单 · 归属 双 · 主模型 deepseek 定契约 + Hy4 接实现
  - 验收：构建、测试、零残留、安装、卸载



---

## 附录 A：覆盖度自测

### 逐模块条目数（本清单实际条目）

| 模块 | 任务数 | WSL | Windows | 双 |
|---|---:|---:|---:|---:|
| 0 环境与范围 | 8 | 3 | 2 | 3 |
| 1 工程骨架 | 8 | 3 | 1 | 4 |
| 2 Core 最小闭环 | 10 | 7 | 2 | 1 |
| 3 进程监督 | 9 | 3 | 6 | 0 |
| 4 主窗口与热键 | 9 | 4 | 5 | 0 |
| 5 Snow Shot | 27 | 9 | 17 | 1 |
| 6 Filee | 20 | 10 | 9 | 1 |
| 7 MFT 搜索 | 14 | 5 | 9 | 0 |
| 8 WASM 沙箱 | 10 | 8 | 1 | 1 |
| 9 打包与稳定性 | 9 | 2 | 5 | 2 |
| **合计** | **124** | **54** | **57** | **13** |

### 与原文 §3 任务总表对照

**策划裁决（2026-12-15）：以阶段表为准。** 第 4~13 章阶段表是执行事实源，本清单按 124 条逐条列出。

- 任务总数采纳 124 项；`6 Filee` 按 20 项计，保留 `6.3.7 转换 UI`。
- 归属采纳 WSL 54 / Windows 57 / 双 13。
- 原文 §3 原写「合计 123」（WSL 51 / Windows 58 / 双 14），属摘要统计错误；已于 2026-12-15 按阶段表修订为 124 / 54 / 57 / 13（MVP 100 项），现在与阶段表一致。

### 差异说明（策划裁决后）

1. **总数**：§3 原记 123，已修订为 124（MVP 100 项）。`6 Filee` 原记 19 项，已修订为 20 项（多出的 `6.3.7 转换 UI` 保留）。
2. **归属分布**：§3 原记 51 / 58 / 14，已修订为 WSL 54 / Windows 57 / 双 13，与阶段表逐行标记一致。
3. **编号 `X.9`**：「0.1 至 9.9 覆盖」按模块覆盖解释：模块 0~9 均有任务即算覆盖，不要求每个模块存在 `.9` 编号。模块 0、1、5、6 没有 `.9` 是编号分段结果，不是缺项。
4. **后续处理**：本次由策划者裁决，不升级 MiniMax-M4；除非出现新的任务编号冲突或归属矛盾。S01 禁止改原文档，原文档修订已另开小任务完成（仅改 `docx/工具箱开发分工.md` §3 总表及其 MVP 注记）。

### 覆盖率自测标准（策划裁决后）

阶段表抽取出的 124 个编号与 `docs/TASK_TRACKER.md:322` 起的清单必须完全一致：无遗漏、无新增、无重复、顺序一致，即覆盖率 100%。

## 附录 B：原文档未改动证据

S01 生成本清单时，三份原文档均未改动，SHA256 前后一致：

```text
850D0E40D21A852FEE8D139FFE4CA714F3F4B4671B8F2CE6C023DEEDFAE108B6  docx/工具箱方案讨论.md
95489092FB5030C3BB79F2975B8C4057B1473F3DACAAC9A63E70D1A0C3E723B9  docx/工具箱分工.md
F72433A2646A6115A584320A18EE96A561E7ADAEA45BCB2DD507F643234BD522  docx/工具箱开发分工.md
```

后续修订小任务按策划裁决只改了 `docx/工具箱开发分工.md` 的 §3 总表及其下 MVP 注记，修订后 SHA256：

```text
8EDBFCCC910C35DBB6411D47156906D5C260E21C72D774AD9D428A4321035E8C  docx/工具箱开发分工.md
```

`docx/工具箱方案讨论.md` 与 `docx/工具箱分工.md` 保持 S01 时的哈希不变。

复核命令：

```powershell
Get-FileHash docx/工具箱方案讨论.md,docx/工具箱分工.md,docx/工具箱开发分工.md -Algorithm SHA256
```
