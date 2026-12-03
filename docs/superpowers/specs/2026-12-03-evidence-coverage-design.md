# Bằng chứng và độ phủ yêu cầu (Evidence & Coverage) — Design

Ngày: 2026-12-03 · Trạng thái: chờ duyệt (đã qua soát độc lập) · Quy mô: dự án (Rust + hook + MCP + web + skill + tài liệu)

Tham khảo: [tài liệu định vị](https://claude.ai/artifact/GWxgh568EWCJifoqKjhT4s), [Claude Code hooks](https://code.claude.com/docs/en/hooks), thiết kế trước đó `2026-12-02-spec-driven-workflow-design.md`.

## 1. Mục đích

Mảng "xem agent làm việc" đã bão hoà (claude-code-kanban, atc-claude-kanban, claudedash, aiwatch, Cline Kanban, Agent View của Anthropic). Mảng quy trình spec-driven có Spec Kit, Kiro, OpenSpec, BMAD. Ma trận nối yêu cầu với task cũng đã có (spec-kit-trace, V-Model pack, ci-guard). Cái chưa ai làm tốt: **chứng minh yêu cầu đã được đáp ứng**, thay vì chỉ chứng minh có ánh xạ.

Plan Atlas hiện cũng đang dựa trên lời khai:

- `complete_task` chỉ đổi status (`src/ops.rs`, `set_task_status_op`).
- `record_converge` nhận con số `gaps` do Claude tự báo; `gaps = 0` thì tính năng thành `converged` (`src/feature/ops.rs`, `record_converge_op`).
- Hook chỉ ghi `PreToolUse`, không biết lệnh nào chạy xong thành công hay thất bại (`src/events/hook.rs`).

Nâng cấp này đặt nguyên tắc cốt lõi cho dự án:

> **Trạng thái của mỗi yêu cầu được suy ra từ bằng chứng, không từ lời khai của agent.**

Câu định vị: *Đừng chỉ xem agent làm gì, hãy xác minh nó đã làm đúng yêu cầu.*

Người dùng đầu tiên: dev tự kiểm agent của mình trên máy cá nhân (*quyết định của người viết*).

## 2. Mục tiêu / Không làm / Thất bại nếu

**Mục tiêu**
- Mỗi task hoàn thành có thể mang **bằng chứng**: commit, lệnh kiểm tra (test, lint, build), file đã sửa.
- Binary **tự kiểm lại** phần kiểm được và gắn nhãn từng bằng chứng là `observed` (binary tự thấy) hoặc `declared` (agent khai, chưa kiểm được).
- Mỗi yêu cầu `FR-xxx` / `SC-xxx` có một **trạng thái suy ra** từ task cover nó và bằng chứng của các task đó (§5).
- Tính năng chỉ thành `converged` khi mọi yêu cầu đạt `verified` (§6).
- Web có tab **Coverage** trên trang tính năng, và người dùng xác nhận tay được từng yêu cầu (§9).
- Chạy được với agent khác Claude Code qua MCP hoặc CLI; khi đó bằng chứng dừng ở mức `declared` hoặc commit đã kiểm.

**Không làm (v1)**
- Không có comment / review hai chiều trên spec, plan.
- Không export trang tĩnh, không tính cost / token.
- Không viết hook cho Codex, Gemini CLI, Cursor.
- Không tự chạy test thay agent, không phân tích nội dung diff, không dùng LLM làm "judge".
- Không lưu output của lệnh, không lưu nguyên văn lệnh mà agent không tự khai (§7).
- Không đầu tư thêm cho live activity, knowledge graph, board. Chúng giữ nguyên.
- Không thêm MCP tool mới (vẫn 18 tool), không thêm skill mới.

**Thất bại nếu**
- Một yêu cầu hiện `verified` mà trong kho không có bản ghi bằng chứng `observed` hoặc xác nhận tay tương ứng.
- Agent ghi hoặc sửa được bằng chứng bằng cách gửi Markdown qua `update_plan` / `write_doc`.
- Việc nhỏ (plain plan) bị ép khai bằng chứng mới đóng được task.
- Hook làm chậm hoặc chặn Claude Code: vẫn phải exit 0, không in gì, xong trong 200 ms.
- Xoá SQLite thì mất bằng chứng. File trong kho phải là nguồn sự thật.
- Vượt ngân sách hiện có: RAM rảnh ≤ 40 MB với 1.000 plan, JS gzip ≤ 200 KB, binary ≤ 20 MB.

## 3. Các hướng đã xét

- A. **Hook tự thu.** Thêm hook sau mỗi lệnh, tự suy ra lệnh nào là test. Agent khó khai gian, nhưng chỉ chạy với Claude Code và phải đoán "lệnh nào là test".
- B. **Agent tự khai qua MCP.** `complete_task` nhận commit, lệnh test, kết quả. Đơn giản, chạy với mọi agent, nhưng vẫn là lời khai.
- C. **Kết hợp — đã chọn (người dùng chốt 2026-12-03).** Agent khai qua MCP; binary kiểm lại phần kiểm được: commit có tồn tại trong repo không, hook có thấy đúng lệnh đó chạy thành công trong lúc làm task không. Mỗi bằng chứng mang nhãn `observed` hoặc `declared`. Không phải đoán lệnh nào là test (agent tự nêu), vẫn chạy được với agent khác ở mức `declared`.

Thứ tự làm đã chốt: (1) mô hình và kho bằng chứng, (2) `complete_task` nhận bằng chứng và kiểm commit, (3) hook sau lệnh, (4) trạng thái yêu cầu, cổng converge và tab Coverage.

## 4. Kho bằng chứng

### 4.1 Vị trí và định dạng

Bằng chứng nằm trong file riêng do server quản lý, cạnh file plan:

```
~/.plan-atlas/plans/<dự-án>/
  2026-11-20-old-plan.md
  evidence/PLAN-shop-007.jsonl          ← bằng chứng của plain plan
  003-product-reviews/
    spec.md  plan.md  ...
    evidence/PLAN-shop-012.jsonl        ← bằng chứng của plan thuộc tính năng
```

- Quy tắc chung: `<thư mục chứa file plan>/evidence/<plan_id>.jsonl`.
- JSON Lines, chỉ ghi nối thêm (append-only), mỗi dòng một bản ghi. Ghi dưới khoá thư mục plan đang dùng (`lock_dir`).
- Không phải `.md` nên bộ lập chỉ mục và import bỏ qua, không bị nhận nhầm thành plan hay doc.
- Không đặt trong `plan.md`: `update_plan` cho Claude ghi đè toàn bộ Markdown, nên bằng chứng nằm trong đó sẽ sửa được. Không MCP tool nào nhận nội dung file này (*quyết định của người viết*).
- `write_doc` và mọi đường ghi nhận `path` từ agent phải từ chối đường dẫn nằm trong `evidence/`.

### 4.2 Bản ghi

Hai loại bản ghi, phân biệt bằng trường `type`.

**`completion`** — ghi mỗi lần một task được hoàn thành kèm bằng chứng:

```json
{"type":"completion","task":"TASK-004","at":"2026-12-03T10:21:44+07:00","via":"mcp",
 "commits":[{"sha":"9f2c1ab…(40 ký tự)","verified":true,"repo":"/home/me/shop","files":["src/review.rs","tests/review.rs"]}],
 "checks":[{"command":"cargo test review","result":"pass","observed_at":"2026-12-03T10:20:58+07:00"},
           {"command":"yarn lint","result":"unobserved"}],
 "edits_observed":7,
 "note":"…"}
```

- `via`: `mcp` | `cli` | `web`.
- `commits[].verified`: binary đã thấy commit trong repo (§7.1). `files`: tối đa 200 đường dẫn, lấy từ commit; chỉ có khi `verified`.
- `checks[].result`: `pass` | `fail` | `unobserved` (§7.2). `observed_at` có khi khác `unobserved`.
- `edits_observed`: số sự kiện `Edit` / `Write` / `NotebookEdit` hook đã ghi cho task này kể từ lần `start_task` gần nhất.
- `note`: tuỳ chọn, tối đa 500 ký tự, chỉ để người đọc.
- `command` tối đa 500 ký tự; tối đa 10 check và 20 commit mỗi lần.

**`confirmation`** — người dùng xác nhận tay một yêu cầu trên web:

```json
{"type":"confirmation","requirement":"SC-002","confirmed":true,"at":"2026-12-03T11:02:10+07:00"}
```

**Quy tắc đọc**
- Với mỗi task: bản ghi `completion` **mới nhất** là bằng chứng hiện hành. Task không ở trạng thái `done` thì coi như không có bằng chứng (mở lại task rồi làm xong lại sẽ ghi bản mới).
- Với mỗi yêu cầu: bản ghi `confirmation` mới nhất quyết định (`confirmed: false` là thu hồi).
- Dòng hỏng hoặc `type` lạ: bỏ qua, thêm một `Warning` cho plan, không báo lỗi.
- Bằng chứng được đọc lúc nạp plan / tính năng, không lập chỉ mục trong SQLite (file nhỏ; *quyết định của người viết*, builder được đổi nếu đo thấy chậm).

## 5. Trạng thái suy ra

Hàm thuần, đặt cạnh `src/feature/state.rs`, cùng kiểu với `derive` hiện có: nhận spec, plan, bằng chứng; không lưu kết quả.

### 5.1 Mức bằng chứng của một task đã `done`

| Mức | Điều kiện (xét bản `completion` hiện hành) |
|---|---|
| `failing` | có check `result: fail` |
| `verified` | có ít nhất một check `pass`, không có check `fail` |
| `implemented` | không có check `pass`, nhưng có commit `verified: true` hoặc `edits_observed > 0` |
| `claimed` | còn lại: không có bản ghi, hoặc chỉ có thứ agent khai mà binary không thấy |

### 5.2 Trạng thái của một yêu cầu

Xét các task có `covers` chứa mã yêu cầu. Lấy điều kiện đầu tiên đúng, từ trên xuống:

| Trạng thái | Điều kiện | Ý nghĩa cho người đọc |
|---|---|---|
| `verified` | có `confirmation` hiện hành `confirmed: true` | người dùng đã xác nhận |
| `uncovered` | không task nào cover | chưa ai định làm |
| `failing` | có task cover ở mức `failing` | lần kiểm tra gần nhất thất bại |
| `planned` | có task cover chưa `done` | đang làm |
| `claimed` | mọi task cover đã `done`, có task ở mức `claimed` | agent nói xong, chưa có gì kiểm được |
| `implemented` | mọi task cover đã `done`, mức thấp nhất là `implemented` | có thay đổi thật, chưa thấy kiểm tra |
| `verified` | mọi task cover đã `done` và đều ở mức `verified` | có kiểm tra chạy qua trong lúc làm |

`claimed` là thứ mà các công cụ khác gọi là "done". Tách nó ra khỏi `implemented` và `verified` là điểm khác biệt của sản phẩm.

**Giới hạn phải nói thật trên giao diện và README:** `verified` nghĩa là "một lệnh kiểm tra do agent nêu đã chạy thành công trong lúc làm task cover yêu cầu này". Nó không chứng minh phần mềm đúng. Lệnh kiểm tra luôn hiển thị nguyên văn để người đọc tự đánh giá (ví dụ thấy `|| true`).

### 5.3 Tổng hợp cho tính năng

`Derived` thêm `coverage`: danh sách trạng thái từng yêu cầu (kèm id các task cover), và bộ đếm theo trạng thái. `get_feature`, `GET /api/features/{id}` và danh sách tính năng trả về bộ đếm này.

Plain plan không có yêu cầu: chỉ có mức bằng chứng của từng task (§5.1), hiển thị trong panel task.

## 6. Cổng converge

`record_converge(feature_id, gaps)` giữ nguyên chữ ký. Thay đổi:

- Server tính `unverified` = số yêu cầu chưa ở `verified` tại thời điểm gọi, và ghi vào vòng: `{ round, gaps, unverified, at }`. Trường `unverified` có `serde(default)` để đọc được frontmatter cũ.
- Tính năng thành `converged` **chỉ khi** `gaps == 0` **và** `unverified == 0`. Ngược lại là `active`.
- Kết quả trả về cho agent liệt kê từng yêu cầu chưa `verified`, kèm trạng thái và việc cần làm (chạy kiểm tra rồi khai lại, tạo task cover, hoặc nhờ người dùng xác nhận trên web).
- Bước Converge trên bản đồ luồng: `Done` khi vòng cuối có `gaps == 0` và `unverified == 0`; thêm cờ `EvidencePending` khi `gaps == 0` nhưng `unverified > 0`.
- Khi người dùng xác nhận tay yêu cầu cuối cùng còn thiếu mà vòng cuối có `gaps == 0`, tính năng **không** tự chuyển `converged`; agent gọi lại `record_converge` (*quyết định của người viết*: status chỉ đổi qua một đường, dễ lần vết).

Tương thích ngược: tính năng đã `converged` trước bản này giữ nguyên status (status lưu trong frontmatter, không tính lại). Tab Coverage của chúng vẫn hiện trạng thái thật, phần lớn là `claimed`.

## 7. Thu thập và kiểm chứng

### 7.1 Commit

Khi `complete_task` nhận `commits`, server kiểm trong thư mục làm việc của tiến trình (MCP server và CLI đều chạy tại thư mục dự án; xem `default_project` trong `src/mcp.rs`):

- commit tồn tại → `verified: true`, lưu sha đầy đủ 40 ký tự, gốc repo, danh sách file đổi (tối đa 200);
- không tìm thấy, không phải repo git, hoặc không có `git` → `verified: false`, vẫn lưu sha như agent khai, không báo lỗi.

Cách gọi git (tiến trình `git` hay thư viện) để builder chọn, theo cách `src/import.rs` đang dò repo và trong ngân sách binary. Mỗi lần gọi có giới hạn thời gian 2 giây.

### 7.2 Lệnh kiểm tra

Agent nêu **nguyên văn** lệnh đã chạy. Server không đoán lệnh nào là test.

**Hook** (thêm vào `HOOK_EVENTS` trong `src/setup.rs`, matcher `Bash`):

| Sự kiện | Ghi nhận |
|---|---|
| `PostToolUse` | lệnh chạy thành công |
| `PostToolUseFailure`, `is_interrupt` không phải `true` | lệnh thất bại |
| `PostToolUseFailure`, `is_interrupt: true` | bỏ qua |

- Hook chỉ ghi khi session đang gắn với một task (bảng `sessions`), vào bảng `events` với `kind` mới (`post_tool`), cột mới `ok` (0/1) và `cmd_hash`.
- `cmd_hash` = blake3 của lệnh đã chuẩn hoá (cắt khoảng trắng hai đầu, gộp mọi dãy khoảng trắng thành một dấu cách). **Không lưu nguyên văn lệnh và không lưu output**, vì lệnh có thể chứa token (*quyết định của người viết*).
- Schema SQLite lên v5, thêm hai cột bằng `ALTER TABLE` theo cách `add_feature_column` đang làm.
- Tài liệu hooks nói `PostToolUse` chạy "after a tool call succeeds" và `PostToolUseFailure` "after a tool call fails", nhưng không nói rõ lệnh Bash thoát mã khác 0 đi đường nào. **Builder phải kiểm bằng một lần chạy thật** (`false` và `true`) trước khi viết phần này; nếu lệnh thoát khác 0 vẫn đi vào `PostToolUse`, đọc kết quả từ payload thay vì từ tên sự kiện.

**Đối chiếu khi hoàn thành task:** với mỗi check được khai, server băm lệnh theo cùng cách và tìm sự kiện `post_tool` của đúng `(plan_id, task_id)` có cùng `cmd_hash`, kể từ lần `start_task` gần nhất. Lấy sự kiện **mới nhất**:

- `ok = 1` → `pass`; `ok = 0` → `fail`; không có → `unobserved`.

Sự kiện bị dọn sau `EVENT_RETENTION_DAYS`, nên kết quả đối chiếu được chép vào file bằng chứng ngay lúc hoàn thành task.

**Giới hạn đã biết** (ghi vào README và skill):
- Lệnh có pipe (`cargo test | tail`) trả mã thoát của lệnh cuối. Skill yêu cầu chạy lệnh kiểm tra không pipe.
- Khớp chính xác theo chuỗi: khai `cargo test` nhưng đã chạy `cargo test --lib` thì là `unobserved`.
- Lệnh chạy khi session chưa `start_task` thì không được ghi.

### 7.3 Hoàn thành task

`complete_task` (MCP) thêm tham số tuỳ chọn:

```json
{ "plan_id": "PLAN-shop-012", "task_id": "TASK-004",
  "evidence": { "commits": ["9f2c1ab"], "checks": ["cargo test review"], "note": "…" } }
```

Hành vi, theo thứ tự:

1. Không có `evidence`: như hiện nay, chỉ đổi status. Với plan thuộc tính năng, kết quả trả về kèm một dòng nhắc rằng task sẽ ở mức `claimed`. Không bao giờ từ chối vì thiếu bằng chứng.
2. Có `evidence`: kiểm commit (§7.1), đối chiếu check (§7.2), đếm `edits_observed`.
3. Nếu có check ra `fail`: **từ chối**, không đổi status, không ghi bản ghi; thông báo nêu lệnh nào thất bại và lúc nào. Agent sửa rồi chạy lại, hoặc bỏ check đó khỏi lời khai (*quyết định của người viết*: không cho đóng task kèm một kiểm tra mà chính binary thấy đỏ).
4. Ngược lại: ghi bản `completion`, đổi status sang `done`, trả về plan kèm mức bằng chứng của task.

Bước 2 đến 4 nằm trong một lần giữ khoá thư mục plan.

**CLI** (đường cho agent khác): `plan-atlas task done <plan> <task> [--commit <sha>]... [--check "<lệnh>"]... [--note "<text>"]`, dùng chung một hàm op với MCP.

**Web / `PATCH /api/plans/{id}/tasks/{task}`**: giữ nguyên, không nhận bằng chứng. Task đóng từ web ở mức `claimed`.

`start_task` không đổi. Mốc "lần `start_task` gần nhất" lấy từ bảng `sessions` / `events` hiện có; nếu không xác định được thì xét mọi sự kiện còn lưu của task đó.

## 8. Hook và cài đặt

- `HOOK_EVENTS` thêm `PostToolUse` và `PostToolUseFailure`. Hai sự kiện này dùng matcher `Bash`; `PreToolUse` giữ matcher `*`. Cấu trúc `(tên, có matcher?)` hiện tại cần mang thêm giá trị matcher.
- `plan-atlas uninstall-claude` gỡ cả hai sự kiện mới (đi qua `remove_hooks` hiện có).
- Nâng cấp: khi khởi chạy bản mới mà hook của Plan Atlas **đã được cài** trong `settings.json`, tự thêm hai sự kiện còn thiếu, có backup như `setup` đang làm. Không bao giờ cài hook khi người dùng đã từ chối setup (cùng quy tắc với `refresh_skills`).
- Bộ xử lý hook giữ nguyên cam kết: exit 0, không in gì, xong trong 200 ms, nuốt mọi lỗi. Payload thiếu trường hoặc khác dạng thì bỏ qua sự kiện.

## 9. Web

### 9.1 Tab Coverage

Trang tính năng thêm tab **Coverage** ("Độ phủ"), đứng sau **Flow**. Tab mặc định vẫn là Flow.

```
Coverage   ▓▓▓▓▓▓▓░░░░░  7 / 12 verified · 2 implemented · 1 claimed · 1 failing · 1 uncovered

 Mã      Yêu cầu                          Trạng thái    Task          Bằng chứng
 FR-001  Người mua viết được đánh giá     ● verified    TASK-002      ✓ cargo test review   (observed 10:20)
                                                                      9f2c1ab · 3 file
 FR-002  Giới hạn 2000 ký tự              ● failing     TASK-011      ✗ cargo test limits   (observed 10:41)
 FR-003  Chủ shop trả lời đánh giá        ● claimed     TASK-005      không có bằng chứng
 FR-004  Thông báo qua email              ○ uncovered   —             —
 SC-001  90% hoàn tất dưới 2 phút         ● verified    TASK-002      Đã xác nhận tay 11:02      [Thu hồi]
 SC-002  Không lộ email người mua         ● implemented TASK-007      7 lần sửa file, không có kiểm tra   [Xác nhận]
```

- Sắp xếp mặc định: trạng thái cần chú ý lên trước (`failing`, `uncovered`, `claimed`, `planned`, `implemented`, `verified`), trong mỗi nhóm theo mã.
- Mỗi bằng chứng mang nhãn chữ `observed` hoặc `declared`, không chỉ phân biệt bằng màu. Lệnh hiển thị nguyên văn.
- Bấm mã yêu cầu: dùng lại cơ chế highlight hiện có (`web/src/lib/highlight`) để nhảy sang Flow / Spec.
- Bấm task: mở panel task hiện có.
- Nút **Xác nhận** / **Thu hồi** trên từng yêu cầu. Không có nút "xác nhận tất cả" (*quyết định của người viết*: xác nhận hàng loạt làm mất ý nghĩa của bằng chứng).
- Dòng chú thích cố định dưới bảng nêu giới hạn ở §5.2.

### 9.2 Chỗ khác

- **Panel task**: thêm mục "Bằng chứng" hiển thị bản `completion` hiện hành và mức của task.
- **Tab Flow**: ô Converge hiện `gaps` và `unverified` của từng vòng; cờ `EvidencePending` có nhãn riêng. Trạng thái "yêu cầu không task nào cover" đang có lấy từ `coverage` thay vì tính riêng ở client (`FeatureFlow.svelte`).
- **Thẻ tính năng** ở trang dự án: thêm bộ đếm `7/12 verified`.
- Chuỗi mới có đủ trong `web/src/locales/en.json` và `vi.json`. Kiểu TypeScript sinh từ Rust bằng `ts-rs` như hiện tại.

### 9.3 API

- `GET /api/features/{id}` và danh sách tính năng: thêm `coverage` (§5.3). `GET /api/plans/{id}`: thêm bằng chứng hiện hành của từng task.
- `PATCH /api/features/{id}/requirements/{req}` body `{ "confirmed": true|false }`: ghi bản `confirmation`. Dùng đúng lớp bảo vệ ghi hiện có (kiểm `Host`, header `X-Plan-Atlas`). Mã yêu cầu không có trong spec → 404.
- Thay đổi bằng chứng phát sự kiện SSE để trang tự cập nhật, theo đường đang dùng cho thay đổi plan.

## 10. Skill và tài liệu

- `atlas-implement`: khi xong task, gọi `complete_task` kèm `evidence` (commit nếu đã commit, các lệnh kiểm tra đã chạy, nguyên văn, không pipe). Nếu bị từ chối vì check thất bại thì sửa và chạy lại, không bỏ check để lách.
- `atlas-converge`: bước 2 đọc `coverage` từ `get_feature`; mỗi yêu cầu chưa `verified` là một gap cần xử lý (chạy kiểm tra, tạo task, hoặc nêu rõ cho người dùng cần xác nhận tay trên web). Phần "Loop and exit" nêu điều kiện mới ở §6.
- Skill `plan-atlas` (`assets/skill/SKILL.md.tmpl`): một đoạn ngắn về bằng chứng cho plain plan (tuỳ chọn, khuyến khích).
- Mô tả tool `complete_task` và `record_converge` trong `src/mcp.rs` cập nhật theo.
- README (en + vi), `site/`, CHANGELOG: mục tính năng mới, bảng trạng thái ở §5.2, giới hạn ở §5.2 và §7.2, số hook mới (6 sự kiện). Câu mở đầu README đổi theo định vị mới ở §1; chữ cụ thể để builder đề xuất, người dùng duyệt trong PR.

## 11. Kiểm thử

Theo cách dự án đang làm (test tích hợp trong `tests/`, test component trong `web/`):

- Hàm suy trạng thái: bảng ca cho từng dòng ở §5.1 và §5.2, gồm thứ tự ưu tiên (xác nhận tay thắng `failing`; `uncovered` thắng `planned`).
- Kho bằng chứng: bản mới nhất thắng; mở lại task; dòng hỏng thành warning; xoá SQLite rồi dựng lại vẫn còn bằng chứng.
- `complete_task`: không bằng chứng; commit có thật và không có thật (repo git tạm); check `pass` / `fail` / `unobserved`; từ chối khi `fail` không đổi file nào.
- Hook: payload `PostToolUse` và `PostToolUseFailure`, bỏ qua khi `is_interrupt`, bỏ qua khi session chưa gắn task, vẫn trong 200 ms.
- Setup: cài, gỡ, nâng cấp từ bộ hook 4 sự kiện; không cài khi setup bị từ chối.
- Converge: bốn tổ hợp của `gaps` và `unverified`; frontmatter cũ không có `unverified`.
- `update_plan` / `write_doc` không ghi được vào `evidence/`.
- Web: tab Coverage (sắp xếp, nhãn, xác nhận / thu hồi), panel task, bộ đếm.

## 12. Để lại cho builder

- Tên kiểu, tên hàm, cách chia module (gợi ý: `src/evidence/` với `model`, `store`, `verify`; hàm suy trạng thái cạnh `feature/state.rs`).
- Cách gọi git và cách lấy mốc `start_task`.
- Bố cục chi tiết, màu và biểu tượng của tab Coverage, trong hệ thống style hiện có.
- Chia thành mấy PR; thứ tự bắt buộc là thứ tự ở §3.

## 13. Sau v1 (không thuộc thiết kế này)

Theo thứ tự ưu tiên từ tài liệu định vị: review hai chiều (comment trên web, agent đọc qua MCP); export trang tĩnh cho người không dùng terminal; bộ thu bằng chứng cho agent khác; chế độ cài "lite".
