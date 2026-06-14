# Deployer - 云服务器发布助手

基于 Rust 构建的云服务器发布助手命令行工具，支持 Node.js、Python、Go 三类项目的自动化部署。

## 功能特性

| 模块 | 功能 | 说明 |
|------|------|------|
| 项目扫描 | `deployer info` | 自动检测项目类型（Node/Python/Go）、入口文件、构建目录 |
| 环境检查 | `deployer check` | 验证所需工具版本（node≥18, python≥3.9, go≥1.21, ssh） |
| 依赖安装 | 流水线自动执行 | npm ci / pip install / go mod download |
| 构建打包 | `deployer build` | 构建产物并计算 SHA256 校验 |
| 远程上传 | `deployer upload` | SCP 传输，支持断线重试、进度条 |
| 服务重启 | `deployer restart` | 支持 systemd / pm2 / supervisor |
| 健康检查 | `deployer health` | HTTP 轮询，可配置重试次数和间隔 |
| 版本回滚 | `deployer rollback` | SQLite 记录版本历史，一键恢复 |
| 密钥管理 | `deployer keys` | AES-256-GCM 加密存储，Argon2 密钥派生 |
| 发布日志 | `deployer logs` | SQLite 记录每次部署的状态、耗时、错误 |
| 通知提醒 | 自动触发 | 支持 Slack / 钉钉 / 飞书 / 邮件 |

## 问题解决

| 问题 | 解决方案 |
|------|----------|
| 路径错误 | 使用 `dunce` 避免 Windows UNC 路径问题，全部使用 `PathBuf::join()` |
| 构建失败 | 捕获 stderr，显示详细诊断信息，自动中止流水线 |
| 远程连接中断 | 指数退避重试（可配置最大重试次数和延迟） |
| 端口占用 | 部署前端口可用性检查，可选杀死占用进程 |
| 回滚版本缺失 | SQLite 完整性检查，列出所有可用版本 |
| 密钥泄露风险 | AES-GCM 加密密钥库 + 内存清零（zeroize）+ .gitignore 强制排除 |

## 目录结构

```
deployer/
├── Cargo.toml                 # 依赖配置
├── deploy.example.toml        # 示例配置文件
├── src/
│   ├── main.rs                # 入口：CLI 解析、命令分发
│   ├── lib.rs                 # 库导出（供集成测试使用）
│   ├── cli.rs                 # Clap 命令定义
│   ├── config.rs              # TOML 配置加载与验证
│   ├── errors.rs              # 错误类型（thiserror）
│   ├── db/                    # SQLite 数据库
│   │   ├── mod.rs             # 连接管理
│   │   ├── migrations.rs      # Schema 创建
│   │   ├── logs.rs            # 部署日志 CRUD
│   │   └── versions.rs        # 版本历史 CRUD
│   ├── pipeline/              # 部署流水线
│   │   ├── mod.rs             # 编排器（顺序、中止、回滚）
│   │   ├── context.rs         # 流水线共享状态
│   │   ├── scan.rs            # 项目扫描
│   │   ├── env_check.rs       # 环境检查
│   │   ├── deps.rs            # 依赖安装
│   │   ├── build.rs           # 构建打包
│   │   ├── upload.rs          # 远程上传（带重试）
│   │   ├── restart.rs         # 服务重启
│   │   └── health.rs          # 健康检查
│   ├── rollback/              # 版本回滚
│   │   ├── mod.rs             # 回滚逻辑
│   │   └── strategy.rs        # 回滚策略（全量/仅二进制/保留配置）
│   ├── keys/                  # 密钥管理
│   │   ├── mod.rs             # 对外接口
│   │   ├── store.rs           # AES-GCM 加密密钥库
│   │   └── agent.rs           # SSH Agent 集成
│   ├── notify/                # 通知提醒
│   │   ├── mod.rs             # 通知分发
│   │   ├── webhook.rs         # Slack/钉钉/飞书
│   │   └── email.rs           # SMTP 邮件
│   ├── logging/               # 日志查询
│   │   ├── mod.rs
│   │   └── query.rs           # 日志格式化
│   ├── remote/                # 远程操作
│   │   ├── mod.rs
│   │   ├── session.rs         # SSH 连接管理
│   │   ├── transfer.rs        # SCP 文件传输
│   │   └── exec.rs            # 远程命令执行
│   ├── project/               # 项目类型
│   │   ├── mod.rs             # 类型检测
│   │   ├── node.rs            # Node.js 逻辑
│   │   ├── python.rs          # Python 逻辑
│   │   └── golang.rs          # Go 逻辑
│   └── util/                  # 工具
│       ├── mod.rs
│       ├── paths.rs           # 跨平台路径处理
│       ├── retry.rs           # 指数退避重试
│       ├── port.rs            # 端口检查
│       └── process.rs         # 子进程执行
├── tests/
│   ├── integration/           # 集成测试
│   │   ├── cli_test.rs        # CLI 端到端测试
│   │   ├── config_test.rs     # 配置加载测试
│   │   ├── db_test.rs         # 数据库操作测试
│   │   └── pipeline_test.rs   # 项目检测测试
│   └── fixtures/              # 测试固件
│       ├── node_project/
│       ├── python_project/
│       ├── go_project/
│       └── deploy.toml
└── scripts/
    └── setup_test_server.sh   # E2E 测试服务器搭建
```

## 核心命令

```bash
# 初始化项目配置
deployer init                          # 生成 deploy.toml（自动检测项目类型）

# 完整部署流水线
deployer deploy --target production    # 扫描→构建→上传→重启→健康检查
deployer deploy --target staging --skip-build --tag v1.2.3

# 单独执行各步骤
deployer build                         # 仅本地构建
deployer upload --target production    # 仅上传产物
deployer restart --target production   # 仅重启服务
deployer health --target production    # 仅健康检查

# 版本管理
deployer rollback --target production                  # 回滚到上一版本
deployer rollback --target production --version v1.0   # 回滚到指定版本
deployer rollback --target production --list           # 列出可用版本

# 日志查看
deployer logs                          # 最近 20 条
deployer logs -n 50 --target staging   # 指定数量和目标
deployer logs --status failed --json   # 按状态过滤，JSON 输出

# 密钥管理
deployer keys add prod_key --file ~/.ssh/id_ed25519    # 添加 SSH 密钥
deployer keys list                                      # 列出所有密钥
deployer keys remove old_key                           # 删除密钥
deployer keys rekey                                    # 更换主密码

# 验证配置
deployer check                         # 验证配置和本地环境
deployer check --remote                # 同时测试远程连接
deployer info                          # 显示项目信息

# 全局选项
deployer -v deploy --target prod       # 详细输出
deployer --non-interactive deploy ...  # CI 模式（无交互提示）
deployer --config custom.toml deploy   # 指定配置文件
```

## 配置格式 (deploy.toml)

```toml
[project]
name = "my-app"
type = "node"                        # node | python | go
entry = "src/index.ts"               # 入口文件
build_dir = "dist"                   # 构建产物目录
artifact_pattern = "dist/**"         # 上传文件 glob

[project.build]
command = "npm run build"            # 自定义构建命令
env = { NODE_ENV = "production" }    # 构建环境变量
platform = "linux-amd64"             # 交叉编译目标（Go）

[project.deps]
command = "npm ci"                   # 自定义依赖安装命令
skip = false                         # 跳过依赖安装

[servers.production]
host = "10.0.1.50"
port = 22
user = "deploy"
key = "prod_key"                     # 密钥库中的名称
deploy_path = "/opt/apps/my-app"
backup_path = "/opt/apps/my-app/backups"

[servers.production.service]
type = "systemd"                     # systemd | pm2 | supervisor
name = "my-app"
pre_restart = ""                     # 重启前钩子
post_restart = ""                    # 重启后钩子

[servers.production.health]
url = "http://localhost:3000/health"
expected_status = 200
timeout_secs = 30
retries = 5
interval_secs = 3

[rollback]
max_versions = 10                    # 最多保留版本数
strategy = "full"                    # full | binary_only | config_preserve

[notifications]
on_success = true
on_failure = true

[notifications.slack]
webhook_url = "https://hooks.slack.com/..."
channel = "#deploys"

[notifications.dingtalk]
webhook_url = "https://oapi.dingtalk.com/robot/send?access_token=..."
secret = "SEC..."

[notifications.email]
smtp_host = "smtp.example.com"
smtp_port = 587
from = "alerts@example.com"
to = ["dev@example.com"]
password_key = "smtp_password"       # 密钥库中的 SMTP 密码

[advanced]
retry_max_attempts = 3               # 最大重试次数
retry_base_delay_ms = 1000           # 重试基础延迟
retry_max_delay_ms = 30000           # 重试最大延迟
upload_chunk_size = "4MB"
port_check = true                    # 部署前检查端口
connection_timeout_secs = 10
```

## 执行流程

```
deployer deploy --target production

┌──────────────────────────────────────────────────────┐
│  1. 加载配置 → 解析 deploy.toml, 确定目标服务器        │
│  2. 项目扫描 → 检测类型, 验证入口文件                   │
│  3. 环境检查 → 验证 node/python/go/ssh 版本            │
│  4. 依赖安装 → npm ci / pip install / go mod download │
│  5. 构建打包 → 执行构建, 验证产物, 计算 SHA256         │
│  6. 备份当前 → SSH 快照当前版本到 backup_path          │
│  7. 远程上传 → SCP 传输 + 进度条 + 断线重试           │
│  8. 服务重启 → systemctl/pm2 重启 + 前后钩子          │
│  9. 健康检查 → HTTP 轮询，验证服务正常                 │
│ 10. 记录通知 → 写入 SQLite + 发送 Webhook/邮件        │
├──────────────────────────────────────────────────────┤
│  失败处理（步骤 7-9）:                                 │
│  → 自动回滚 → 恢复备份 → 重启旧版本 → 通知失败        │
└──────────────────────────────────────────────────────┘
```

## 测试方案

### 单元测试
```bash
cargo test                    # 运行所有测试
cargo test --lib              # 仅库内单元测试
```

测试覆盖:
- `util/retry.rs` - 重试逻辑、退避时间、最大次数
- `pipeline/env_check.rs` - 版本比较
- `config.rs` - TOML 解析、默认值、验证
- `db/` - SQLite CRUD 操作
- `keys/store.rs` - 加解密往返测试

### 集成测试
```bash
cargo test --test '*'         # 运行集成测试
```

测试覆盖:
- CLI 命令调用（assert_cmd）
- 配置加载和验证
- 数据库全生命周期
- 项目类型检测（使用 fixtures）

### E2E 测试（需 Docker）
```bash
./scripts/setup_test_server.sh          # 启动 SSH 测试容器
deployer deploy --target test_container  # 完整部署
deployer rollback --target test_container # 验证回滚
```

## 安装启动

### 编译要求

- Rust ≥ 1.75
- C 编译器（用于编译 SQLite）:
  - **Linux/macOS**: `gcc` 或 `clang`（通常已预装）
  - **Windows**: 安装 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) 或 MinGW-w64

### 安装步骤

```bash
# 克隆并编译
git clone <repo-url> && cd deployer
cargo build --release

# 安装到系统
cargo install --path .

# 验证安装
deployer --version
```

### 快速开始

```bash
# 1. 进入项目目录
cd /path/to/your-project

# 2. 初始化配置（自动检测项目类型）
deployer init

# 3. 编辑 deploy.toml 填入服务器信息
# 4. 添加 SSH 密钥到加密密钥库
deployer keys add prod_key --file ~/.ssh/id_ed25519

# 5. 验证配置
deployer check --remote

# 6. 执行部署
deployer deploy --target production

# 7. 查看日志
deployer logs
```

### 环境变量

| 变量 | 说明 |
|------|------|
| `DEPLOYER_KEYSTORE_PASSWORD` | 密钥库主密码（CI 环境使用，避免交互提示） |

## 技术栈

- **Rust** - 系统编程语言
- **Clap 4** - CLI 框架（derive 宏）
- **rusqlite** - SQLite 数据库（bundled）
- **TOML / serde** - 配置序列化
- **tokio** - 异步运行时
- **reqwest** - HTTP 客户端（健康检查、Webhook）
- **aes-gcm + argon2** - 密钥加密
- **indicatif** - 进度条
- **lettre** - SMTP 邮件
- **tracing** - 结构化日志

## License

MIT
