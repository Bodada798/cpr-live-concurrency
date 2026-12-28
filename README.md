# CPR · 实时并发

[插件合集](https://github.com/Bodada798/cpr-plugins) · `community.live-concurrency` · v1.5.4 · [MIT](LICENSE)

按匿名账号查看已用槽位、容量和占用时长。只读管理数据，不解析用户名。

打开管理页即可查看当前快照。页面每 5 秒请求一次，后端缓存 2 秒。建议先对照 CPR 原生账号页核对总数与槽位。

- 账号编号按本次快照的记录 ID 排序产生。增删账号后，编号可能变化，不能用于跨时段追踪用户。
- 通过宿主管理接口读取账号列表及并发详情。页面仅返回序号、已知提供商类别、启用状态、槽位和时长，不显示账号名、邮箱、Key 或请求内容。不做用户归属分析、排队追踪或额度预测。
- 账号列表最多读取 100 页，每页 100 条。只为前 12 个符合条件的活跃账号取第一页时长（每页最多 100 条）。未显示时长不一定代表空闲。
- 快照总超时为 8 秒。若读取失败，先核对管理接口权限、宿主版本及响应时间。

## 从源码安装

以下命令适用于与目标宿主同架构的 Linux 构建机。使用 Rust 1.99.1+、Git 和 [CPR v3.70.0 的 cpr-plugin CLI](https://github.com/zyycn/codex-proxy-rs/tree/v3.70.0/backend/apps/plugin-cli)。SDK 锁定到该版本，使用 RPC v9。管理页已在 `web/` 中，无需 Node.js。

```sh
git clone https://github.com/Bodada798/cpr-live-concurrency.git
cd cpr-live-concurrency
cargo test --manifest-path backend/Cargo.toml --locked
cargo build --manifest-path backend/Cargo.toml --release --locked
cpr-plugin package --manifest plugin.json \
  --binary backend/target/release/live-concurrency \
  --target "$(rustc -vV | sed -n 's/^host: //p')" \
  --output-dir dist
```

将 `dist/` 中的包导入 CPR 插件管理，创建实例、核对权限后启用。从宿主内打开页面，不要直接打开 HTML。插件以可信进程运行，请仅安装审阅过的构建，并限制管理页访问。
