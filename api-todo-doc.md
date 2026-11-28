# 资源中心：本地发布 + 云端一次性票池

日期：2026-11-25
状态：**方案已确定，尚未实现**。

## 1. 已确定的流程

1. 文件仍在思源学堂，云端**不保存文件字节**。
2. 所有者在本地选择某个上传文件“是否公布”；公布时设置**下载次数上限**。
3. 所有者客户端用本机思源会话，**批量申请一次性 media 直链**，把这一批票一次性上传到云端。
4. 云端只存资源元数据和这批票。
5. 其他人从云端资源页请求下载，云端发一张未使用的票。
6. 对方直接访问 `media.xjtu.edu.cn` 下载，文件流量不经过云端。
7. 一张票只能用一次，所以每发出一张，下载额度减一。

不采用的方式：

- 云端保存 SYXT Cookie / 密码 / 令牌；
- 云端代理文件流量；
- 发布时把文件复制到对象存储；
- 云端只存一条直链给所有人反复使用。

## 2. 校方接口事实

代码位置：`src-tauri/src/school/lms.rs`。

登录态是 `Account.sites["lms"].cookies`，走 `Client::connect`；没有 OAuth scope，也没有可分享的只读令牌。

作业上传是三步：

1. `POST /api/uploads` 创建上传记录，返回 `id`、`storage_type`、`upload_url`；
2. `PUT https://media.xjtu.edu.cn/upload/file/{id}`，multipart 字段 `file`，这一步不带 LMS Cookie；
3. `POST /api/course/activities/{activity}/submissions`，body 的 `uploads` 是第 1 步的 id 数组。

读取附件：

- `GET /api/uploads/{id}/blob`，带 LMS Cookie；
- 成功返回 **302**，`Location` 指向 `media.xjtu.edu.cn`；
- 适配器只接受 `media.xjtu.edu.cn` 的跳转；
- 直接模式下，访问 media 地址不再带 LMS Cookie；
- WebVPN 模式下解析出 `webvpn.xjtu.edu.cn` 映射地址，别人没有 portal 会话打不开。

删除：

- `DELETE /api/uploads/{id}`，带 LMS Cookie；
- 已提交作业引用的文件，删除前要提示风险，不能盲目删。

## 3. 已实测行为（2026-11-25）

测试只使用本机账号能访问的文件和一个自己创建的临时上传；没有访问他人文件，没有打印 URL、文件名、Cookie 或密码；探针代码已撤掉，未提交。

### 3.1 media 直链

| 场景 | 结果 |
| --- | --- |
| WebVPN 映射直链，无凭证 | 302 到 WebVPN 登录页，失败 |
| `media.xjtu.edu.cn` 直链，第一次无 Cookie GET | 200 / 206，成功 |
| 同一直链第二次 GET | 403 |
| 同一直链第二次带上传者 Cookie | 仍 403 |
| 换一条新解析的直链 | 又能成功一次 |
| 未使用的直链，解析后等 60 / 180 / 300 秒再首次 GET | 都成功（206） |

结论：

- 直链是**一次性下载票**；
- 每次重新解析都会生成新票，旧票不会因为新票生成而失效；
- 同一文件连续解析 5 次，得到 5 条不同直链，逐一首次下载全部成功；
- 同一文件并发解析 8 次，得到 8 条不同直链，并发首次下载也全部成功；
- 未使用票至少能活 5 分钟（`token` 不透明）；
- 票不绑定用户，谁先拿到谁用，不能按人撤销。

**票的有效期（2026-11-25 12:27 铸 30 张，按票龄分批首次请求；2026-11-26 10:08 复查）**：

| 票龄 | 结果 |
| --- | --- |
| 1 h 02 m | 1 张 206，存活 |
| 2 h 24 m | 5 张 206，存活 |
| 3 h 29 m | 3 张 206，存活 |
| 21 h 40 m | 剩余 21 张全部 403，已过期 |

结论：未使用票的存活时间在 **3 小时 29 分与 21 小时 40 分之间**，更精确的上限尚未测出。2026-11-27 复查 11-25 发给用户的那条样例直链，同样已是 403。票池补票要在 3 小时内留出余量，不能假设能放一天。

### 3.2 自己上传的文件

没有在已提交作业里找到可下载的本人附件，所以用当前账号创建了一个临时 `.txt` 上传：

- 元数据：`status=ready`、`allow_download=true`、`created_at=2026-11-25T03:59:27Z`、`referenced_at=null`；
- 连续解析 3 次：3 条不同直链；
- 3 条分别无凭证首次 GET：全部 206；
- 同一条再次 GET：403；
- 测试后 `DELETE /api/uploads/{id}` 删除成功。

行为和课程资料一致：**所有权不改变“一次一票”的规则**。

注意：本次样本的 `owner_id` 与 `/api/profile` 的用户 id 不相等，不能靠 `owner_id` 判断上传者；资源中心必须自己记录归属。

### 3.3 文件保存时间与可见性

上传元数据有 `created_at`、`updated_at`、`status`、`deleted`、`reference_id`、`referenced_at`、`allow_download`、`size`、`type`、`source` 等字段，**没有 `expires_at` / TTL**。

- 一个课程附件创建于 2026-09-30，到测试时仍为 `ready`，说明被引用的文件会长期保留；
- 自己的临时上传 `referenced_at=null`，学校何时清理未引用上传没有公开规则；
- 要确认未引用上传的保留时间，只能留一个文件观察数天，本次没有做（已按用户要求删除）。

个人上传列表：

- `GET /api/uploads?page=1`、`/api/my/uploads?page=1`、`/api/resources?page=1` 都是 404；
- 应用目前只能从课程活动/提交记录里看到被引用附件，不能列个人上传区；
- 学校网页版“资料库”应使用了别的列表接口，需要抓包或看前端 JS。

## 4. 资源中心设计

### 4.1 本地

- 资料库/课程附件列表里，所有者对自己的上传选择“公布到资源中心”。
- 公布时设置 `downloadLimit`（总下载次数）和可见范围（公开 / 课程 / 指定人，待定）。
- 客户端批量申请直链：同一次可以解析多张独立票（已验证 5 张连续、8 张并发都成功）。
- 客户端把票批次上传云端；SYXT Cookie 和密码始终只在本机。
- 票池低于阈值或票过期时，客户端在线补票；补票总量不能超过 `downloadLimit`。

### 4.2 云端数据

云端只存元数据和票，不存文件、不存 SYXT 令牌：

```text
resources
  id, ownerCommunityId, ownerLocalAccountId, uploadId,
  title, size, sha256, visibility,
  downloadLimit, issuedCount, status, createdAt

tickets
  id, resourceId, url, state(available/issued/expired),
  createdAt, expiresAt?, issuedTo?, issuedAt?
```

`url` 是 bearer 凭证，必须加密存储，禁止写日志、禁止在错误信息里回显完整地址。

### 4.3 云端接口

```text
POST /resources                 所有者 JWT + 本地元数据
  { uploadId, title, visibility, downloadLimit }
  -> resourceId (pending)

POST /resources/{id}/tickets    所有者 JWT
  { tickets: [{ url, createdAt, expiresAt? }] }
  -> 加密存储；总数不得超过 downloadLimit

GET /resources/{id}/download    消费者 JWT
  -> 校验可见范围与 issuedCount < downloadLimit
  -> 原子取一张 available 且未过期的票，标记 issued，issuedCount++
  -> 返回 { url }

DELETE /resources/{id}          所有者 JWT
  -> 删除资源与未发出的票；已发出的票只能等一次性用掉或过期
```

### 4.4 计数语义

- 云端无法确认消费者是否真的下载成功，只能按“发出票”计数，所以 `issuedCount` 是**已发次数**，不是成功下载次数。
- 消费者领票但没下载，也会消耗一次额度。
- 票过期未使用默认**不返还**额度，除非以后能确认票未被使用。
- 已经发出的票无法撤回；删除资源只能阻止后续发新票。

## 5. 删除

- 云端资源记录直接删除；
- 未发出的票一起删除；
- 已发出的票无法收回，但只能用一次，过期即死；
- 思源侧文件由所有者会话调用 `DELETE /api/uploads/{id}`；
- 已提交作业引用的文件先提示风险，区分“只删云端记录”和“连学校文件一起删”。

## 6. 待验证 / 待定

1. **票的 TTL 上限**：目前只验证未使用票至少活 5 分钟；如果 TTL 很短，云端票池要频繁补票，这是方案最大风险。
2. 大批量开票的学校风控阈值：8 并发正常，更多未压测。
3. 下载额度是总次数还是按人限制；按人限制需要额外记录消费者 id。
4. 可见范围：公开社区、课程群组，还是仅自己/指定人。
5. 票过期未使用是否返还额度（当前建议不返还）。
6. 资源归属标识：建议社区账号 id + 本地账号 id + uploadId，不使用上传元数据的 `owner_id`。

## 7. 接口调试插件（已实现）

提交 `d963938` 已加入：

- `{{lmsCookie}}` 标记，从当前账号 `sites["lms"].cookies` 注入 Cookie；
- 内置「思源学堂 → 附件与资料库」：`GET /api/uploads/{{uploadId}}/blob`、`GET /api/uploads/{{uploadId}}?preview=true`、`POST /api/my-courses`；
- 请求可关闭“跟随重定向”，直接看 302 的 `Location`；
- 注意：每请求一次 media 直链就会消耗一张票。

## 8. 相关代码

- `src-tauri/src/school/lms.rs`：LMS Cookie、`file_url` / `open_file`、`upload`、`homework_submit`、`delete_upload`；
- `src-tauri/src/features/http_panel.rs`：调试后端，`{{lmsCookie}}` 与重定向开关；
- `src/features/plugins/HttpPanelView.vue`：调试页面；
- `dev-docs/architecture/AUTH.md`：`LoginContext` 登录运行时；
- `dev-docs/features/CAMPUS_FEATURES.md`：思源附件/下载的既有说明；
- `~/Developer/HZY/XJTU-ApiHub`：社区 JWT / ApiHub；资源中心尚未实现。
