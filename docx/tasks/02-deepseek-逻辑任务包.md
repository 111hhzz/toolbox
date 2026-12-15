# deepseek-v4.1-flash-1214 逻辑任务包

只给 `deepseek-v4.1-flash-1214` 使用。它是默认编码主力，负责纯 Rust 逻辑、算法、状态机和契约。

## 通用纪律

- 不写 Win32 调用，不接真实 WebView2、截图、Job Object。
- Windows API 相关部分只定义 trait、DTO 和 mock 接口。
- 每个非平凡逻辑必须有单测。
- 测试失败时先根据失败信息修，不扩大范围。

---

## D01 Core 契约与 manifest

**前置：**H01 已建 workspace。  
**归属：**WSL  
**目标：**建立 `ToolManifest`、配置路径、错误类型和 IPC DTO。  

**任务编号：**1.3、1.4、2.1、2.2、2.3、2.4、2.10  

**允许修改：**

- `crates/core-model/`
- `crates/core-runtime/` 中纯逻辑部分
- `tools.toml` 示例文件

**禁止修改：**

- Tauri 入口
- Windows-only crate
- 前端组件

**执行：**

1. 定义 `ToolManifest` 和 `tools.toml` 解析。
2. 定义 typed error。
3. 定义 IPC 请求/响应 DTO。
4. 实现 Tool Registry。
5. 覆盖缺字段、重复 id、未知 execution、按 id/trigger 查询。
6. 内地错误转稳定 IPC 错误码。

**自测：**

```powershell
cargo test -p core-model
cargo test -p core-runtime
cargo clippy -p core-model -p core-runtime --all-targets
```

**交付：**类型定义、测试结果、稳定错误码列表。  
**需要你验收：**错误码是否够用。  
**升级条件：**execution 类型语义不清时交 MiniMax-M4。

---

## D02 dispatch_batch 与 in-flight

**前置：**D01 完成。  
**归属：**WSL  
**目标：**实现批量 IPC 纯路由、并发请求表、取消协议。  

**任务编号：**2.5、2.6、2.9  

**允许修改：**

- `crates/core-runtime/` 纯逻辑部分

**禁止修改：**

- Tauri command
- 前端代码

**执行：**

1. `dispatch_batch(requests)` 接收多个请求并分别路由。
2. 每个请求有 id、超时、取消句柄。
3. 慢请求不能阻塞快请求。
4. 取消请求能传播到 mock handler。
5. 返回顺序和错误策略要稳定。

**自测：**

- 批量成功
- 部分成功部分失败
- 并发慢快混合
- 取消单个请求
- 超时

```powershell
cargo test -p core-runtime
```

**交付：**路由逻辑和测试。  
**需要你验收：**无。  
**升级条件：**请求语义或错误聚合策略反复争议时交 MiniMax-M4 终审。

---

## D03 Supervisor 状态机

**前置：**D01 完成。  
**归属：**WSL  
**目标：**实现进程监督的纯状态机和重启退避算法。  

**任务编号：**3.1、3.2、3.3  

**允许修改：**

- `crates/core-runtime/src/supervisor/`

**禁止修改：**

- 实际 spawn 实现
- Job Object 逻辑

**执行：**

1. 定义 `ProcessSpec`。
2. 定义 started、stdout、stderr、exited、timeout 事件。
3. 实现 OneForOne 重启和指数退避。
4. 用 mock process 测试。

**自测：**

- 正常退出不重启
- 异常退出按退避重启
- 连续失败达到上限停止
- 超时触发清理事件

```powershell
cargo test -p core-runtime
```

**交付：**状态机代码和测试。  
**需要你验收：**无。  
**升级条件：**重启语义不清时停止。

---

## D04 前端 IPC client 与状态管理

**前置：**D01 完成。  
**归属：**WSL  
**目标：**实现前端 IPC client 和基础状态管理。  

**任务编号：**4.4  

**允许修改：**

- 前端 `src/ipc/`
- 前端 `src/stores/`

**禁止修改：**

- Tauri 后端
- 静态 UI 视觉细节

**执行：**

1. 封装 `dispatch_batch` 调用。
2. 封装 channel 订阅接口。
3. loading、success、error 三态可驱动 UI。
4. 用 mock transport 测试。

**自测：**

```powershell
npm run build
npm test
```

若没有 `npm test`，只跑 `npm run build` 并说明缺少前端测试框架，不自行新增框架。

**交付：**IPC client、状态管理、构建结果。  
**需要你验收：**真机 channel 行为，交 Hy4 flash。  
**升级条件：**需要新增测试框架时停止并报告。

---

## D05 截图与 OCR 契约

**前置：**无强依赖。  
**归属：**WSL  
**目标：**定义截图和 OCR 的平台无关契约与 mock。  

**任务编号：**5.1.1、5.1.2、5.2.1、5.2.2  

**允许修改：**

- `tools/snowshot/src/contracts/`
- `tools/snowshot/tests/`

**禁止修改：**

- Win32 截图实现
- OCR 子模块源码

**执行：**

1. 定义 `ScreenshotProvider`。
2. 定义 image bytes 输出。
3. 定义 OCR 输入和 text、boxes、confidence 输出。
4. 写 mock provider。
5. 写固定图片到 OCR 契约测试。

**自测：**

```powershell
cargo test -p snowshot
```

**交付：**契约、mock、测试结果。  
**需要你验收：**无。  
**升级条件：**OCR 输出字段不适应真实子模块时，带真实输出样例升级 MiniMax-M4。

---

## D06 egui 标注状态机

**前置：**D05 完成。  
**归属：**WSL  
**目标：**实现标注工具状态机、撤销重做和命中测试。  

**任务编号：**5.3.1、5.3.2、5.3.3  

**允许修改：**

- `tools/snowshot/src/annotation/`

**禁止修改：**

- egui 窗口布局
- 导出图片实现

**执行：**

1. 当前工具、颜色、线宽、选中对象。
2. 矩形、箭头、文本、马赛克四种对象。
3. 撤销/重做栈。
4. 命中测试。

**自测：**

- 连续撤销
- 撤销后重做
- 新操作清空 redo
- 点击命中矩形
- 马赛克对象可选中

```powershell
cargo test -p snowshot
```

**交付：**状态机代码和测试。  
**需要你验收：**Windows 上看手感，交 Hy4 flash。  
**升级条件：**对象模型需要复杂几何算法时停止。

---

## D07 Filee 路由与 JobQueue

**前置：**S06 有测试数据更好，非必需。  
**归属：**WSL  
**目标：**实现转换图、Dijkstra、三跳限制、引擎优先级、JobQueue。  

**任务编号：**6.1.1 至 6.1.7、6.3.1、6.3.4  

**允许修改：**

- `tools/filee/src/route/`
- `tools/filee/src/jobqueue/`
- `tools/filee/src/adapters/`

**禁止修改：**

- 真实引擎发现
- Windows spawn
- FFmpeg/Pandoc 真实调用

**执行：**

1. 定义 format node、edge、engine cost。
2. Dijkstra 求最短链。
3. 最多三跳。
4. 同成本用引擎优先级稳定打破平局。
5. 定义 CLI adapter trait。
6. 从 stderr 解析进度。
7. 产物校验：存在、非空、扩展名正确。

**自测：**

- 直达
- 一跳
- 三跳可达
- 四跳不可达
- 同成本路径稳定
- 引擎缺失
- 进度解析
- 空产物失败

```powershell
cargo test -p filee
cargo clippy -p filee --all-targets
```

**交付：**路由、队列、adapter trait、测试。  
**需要你验收：**无。  
**升级条件：**转换链业务规则不清时停止。

---

## D08 搜索纯算法

**前置：**无。  
**归属：**WSL  
**目标：**实现可单测的搜索数据结构和算法。  

**任务编号：**7.2 至 7.6  

**允许修改：**

- `tools/search/src/`

**禁止修改：**

- MFT 读取
- Windows 文件遍历
- 索引进程

**执行：**

1. 搜索 UI 所需查询模型。
2. 高亮片段模型。
3. file id、parent id、path 回溯模型。
4. StringArena。
5. 模糊搜索算法。
6. criterion 基准。

**自测：**

```powershell
cargo test -p search
cargo bench -p search
```

**交付：**算法代码、测试和基准输出。  
**需要你验收：**不要把 benchmark 当 Windows 真机性能。  
**升级条件：**搜索排序规则需要产品决策时停止。

---

## D09 WASM 沙箱纯逻辑

**前置：**无。  
**归属：**WSL  
**目标：**定义 WIT、capability 模型、host proxy 和 guest 测试。  

**任务编号：**8.1 至 8.6、8.9、8.10  

**允许修改：**

- `plugins/wasm/`
- WIT 文件
- guest 模板

**禁止修改：**

- Windows 路径语义测试
- 通用 WASI 开放配置
- Core 特权入口

**执行：**

1. 定义 WIT，插件只暴露纯能力调用。
2. 定义文件、剪贴板、网络 capability。
3. wasmtime Engine 不开放通用 WASI。
4. Host capability proxy。
5. 示例文本处理插件。
6. 未授权调用拒绝测试。
7. `execution = "wasm"` manifest 接入。

**自测：**

```powershell
cargo test -p wasm-sandbox
```

**交付：**WIT、沙箱配置、测试、模板。  
**需要你验收：**Windows 路径攻击测试交 Hy4 flash。  
**升级条件：**任何能力模型涉及直接文件系统访问，必须交 MiniMax-M4 终审。

---

## D10 配置迁移

**前置：**D01 完成。  
**归属：**WSL  
**目标：**用户配置结构变化时能安全迁移。  

**任务编号：**9.7  

**允许修改：**

- 配置模块
- 配置文件解析测试

**禁止修改：**

- 用户真实配置目录，测试只能用临时目录

**执行：**

1. 配置加版本号。
2. 旧结构转新结构。
3. 迁移前写临时备份。
4. 失败时保留原文件并报错。

**自测：**

- 无配置
- 旧版本配置
- 当前版本配置
- 损坏配置
- 迁移失败不覆盖原文件

```powershell
cargo test
```

**交付：**迁移代码和测试。  
**需要你验收：**是否保留用户配置语义。  
**升级条件：**迁移可能丢用户数据时停止并交 MiniMax-M4。

跳过的是真实 Windows 集成。风险是 deepseek 可能写出“编译通过但真机行为不对”的代码，所有 Windows 行为任务必须转给 Hy4 flash 验证。
