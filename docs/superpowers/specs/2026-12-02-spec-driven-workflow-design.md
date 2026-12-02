# Quy trình Spec → Plan → Task trong Plan Atlas — Design

Ngày: 2026-12-02 · Trạng thái: chờ duyệt (đã qua soát độc lập) · Quy mô: dự án (Rust + web + skill + tài liệu)

Tham khảo: [github/spec-kit](https://github.com/github/spec-kit) (9 lệnh, bố cục `specs/NNN-feature/`, mã `US/FR/SC/CHK`), [superpowers](https://github.com/obra/superpowers) (brainstorming → spec → writing-plans → thực thi → kiểm chứng).

## 1. Mục đích

Hiện Plan Atlas chỉ gom **plan**. Spec do Claude viết, các tài liệu phụ (research, data-model, ghi chú, báo cáo) sinh ra trong lúc làm task thì nằm rải rác hoặc mất. Người theo dõi (dev, PM, khách hàng) không thấy được một tính năng **đang ở bước nào** và **đã sinh ra những gì, từ đâu**.

Nâng cấp này biến Plan Atlas thành nơi **dẫn dắt** quy trình làm việc theo spec (spec-driven), lấy khung của spec-kit và cách hỏi đáp của superpowers:

1. **Spec là nguồn sự thật** của từng tính năng, lưu trong kho Plan Atlas như plan.
2. **Mỗi spec có đúng một plan** (theo spec-kit và superpowers).
3. **Mọi tài liệu Markdown sinh ra trong lúc làm** được lưu cùng tính năng, gắn với task đã sinh ra nó.
4. **Bản đồ luồng trực quan** cho thấy chính xác tính năng đang ở bước nào, đã sinh ra tài liệu gì và theo cấu trúc nào.
5. **Thao tác nhanh trên web**: tick checklist, xác nhận đường đi, đổi trạng thái task.

Plan Atlas về bản chất vẫn là công cụ **theo dõi**; web chỉ thêm vài thao tác nhanh.

## 2. Mục tiêu / Không làm / Thất bại nếu

**Mục tiêu**
- Khái niệm mới **Tính năng (feature)** = một thư mục trong kho chứa spec, plan, checklist, tài liệu.
- Quy trình 9 bước của spec-kit với **đường tắt 5 bước làm nền** và 3 bước tùy chọn bật theo dấu hiệu (§5).
- Bộ skill `atlas-*` cài vào Claude Code khi `plan-atlas setup`, ghi rõ nguồn tham khảo.
- Công cụ MCP mới để Claude ghi spec/tài liệu/checklist vào kho (Claude không tự ghi file vào `~/.plan-atlas`).
- Web: trang tính năng với tab **Luồng**, **Spec**, **Plan**, **Checklist**, **Tài liệu**; tick checklist; xác nhận đường đi.
- Cập nhật README (en + vi) và trang giới thiệu GitHub Pages (`site/`) mô tả rõ: cài Plan Atlas thì nó sẽ làm gì, áp dụng kỹ thuật gì.

**Không làm (v1)**
- Không ghi bản sao spec/plan vào repo của dự án. Kho Plan Atlas là nơi duy nhất; mất kho thì người dùng tự chịu (đã chốt).
- Không sinh spec ngược cho plan cũ.
- Không trả lời câu hỏi clarify trên web (clarify vẫn là hỏi đáp trong Claude Code) — *quyết định của người viết*.
- Không sửa nội dung spec/plan trên web (chỉ tick checklist, xác nhận đường đi, đổi trạng thái task).
- Không đưa tính năng vào trang Bản đồ kiến thức (Map) hiện có.
- Không tách `tasks.md` riêng như spec-kit (task nằm trong `plan.md`, xem §3).

**Thất bại nếu**
- Bản đồ luồng hiển thị sai bước hiện tại hoặc phải "đoán" — trạng thái mỗi bước phải suy ra được chắc chắn từ file.
- Plan cũ bị hỏng, đổi ID, hoặc file phụ trong thư mục tính năng bị nhận nhầm thành plan.
- Claude bị ép đi đủ 9 bước cho việc nhỏ.
- Vượt ngân sách: RAM rảnh ≤ 40 MB với 1.000 plan, JS gzip ≤ 200 KB, binary ≤ 20 MB.

## 3. Các hướng đã xét

- **1. Mở rộng trên nền đang có — đã chọn.** Thư mục tính năng trong kho; `plan.md` giữ định dạng Plan Atlas (5 mục, task bên trong) thêm trường `story`/`covers`; bộ đọc chung cho các file `.md` khác; thêm công cụ MCP và trang web. Board, tab Flow, `start_task`/`complete_task` chạy tiếp không viết lại. Đánh đổi: không giống y hệt bố cục file `plan.md` + `tasks.md` của spec-kit — giữ quy trình và cách đánh mã, không giữ cách chia file.
- 2. Theo đúng bố cục spec-kit (`tasks.md` riêng, `T001 [P] [US1]`). Giống nhất nhưng phải viết lại parser, Board, Flow, theo dõi task; plan cũ có hai định dạng song song.
- 3. Kho tài liệu dạng đồ thị chung (`kind`/`parent` trong frontmatter). Linh hoạt nhưng lỏng; bản đồ luồng phải suy đoán, trái với yêu cầu "mô tả chính xác".

## 4. Kho dữ liệu

### 4.1 Bố cục

```
~/.plan-atlas/plans/<dự-án>/
  constitution.md                     ← tùy chọn, một file/dự án
  2026-11-20-old-plan.md              ← plan cũ (phẳng) — giữ nguyên, vẫn là plan
  003-product-reviews/                ← thư mục tính năng: tên khớp ^\d{3}-[a-z0-9-]+$
    spec.md                           ← bắt buộc; có spec.md mới là thư mục tính năng
    plan.md                           ← plan duy nhất của tính năng
    research.md  data-model.md  quickstart.md
    contracts/*.md
    checklists/<lĩnh-vực>.md          ← requirements.md, security.md, api.md, ux.md, ...
    analysis.md                       ← báo cáo của bước analyze (ghi đè mỗi lần chạy)
    docs/*.md                         ← tài liệu sinh ra trong lúc làm task
```

- Số `NNN` tăng dần trong mỗi dự án (bắt đầu `001`), tên ngắn 2–4 từ dạng `kebab-case` (giống spec-kit).
- File Markdown vẫn là nguồn sự thật; SQLite chỉ là chỉ mục, xoá đi dựng lại được (giữ nguyên nguyên tắc cũ).

### 4.2 Phân loại file khi lập chỉ mục

Hiện `is_plan_file` coi **mọi** `.md` dưới `plans/` là plan — phải đổi:

| File | Loại |
|---|---|
| `<dự-án>/*.md` (trừ `constitution.md`) | plan (như cũ) |
| `<dự-án>/constitution.md` | constitution |
| `<dự-án>/<NNN-tên>/plan.md` (thư mục có `spec.md`) | plan, gắn với tính năng |
| `<dự-án>/<NNN-tên>/spec.md` | spec |
| `<dự-án>/<NNN-tên>/checklists/*.md` | checklist |
| mọi `.md` khác trong thư mục tính năng | tài liệu (doc) |
| `.md` trong thư mục con không phải thư mục tính năng | plan (giữ hành vi cũ cho bản nhập thủ công) |

`unsorted/` giữ nguyên.

### 4.3 Định dạng

**spec.md** — theo mẫu spec-kit, thêm frontmatter do server quản lý:

```markdown
---
id: FEAT-shop-003                 # server gán
project: shop                     # server gán
feature: 003-product-reviews      # server gán
title: Đánh giá sản phẩm
status: draft | active | converged
created: 2026-12-02
track:                            # do set_track ghi
  proposed: [clarify, checklist]  # bước tùy chọn Claude đề xuất bật
  reasons: { clarify: "2 chỗ NEEDS CLARIFICATION", analyze: "1 user story, 9 task" }
  confirmed: true                 # người dùng đã xác nhận (web hoặc chat)
converge:                         # do record_converge ghi
  - { round: 1, gaps: 4, at: 2026-12-03 }
  - { round: 2, gaps: 0, at: 2026-12-04 }
---
# Feature Specification: Đánh giá sản phẩm
## User Scenarios & Testing
### User Story 1 - Viết đánh giá (Priority: P1)
### Edge Cases
## Requirements
### Functional Requirements
- **FR-001**: ...
### Key Entities
## Success Criteria
- **SC-001**: ...
## Assumptions
## Clarifications
### Session 2026-12-02
- Q: ... → A: ...
```

Parser rút ra: danh sách user story (`US1` từ "User Story 1", kèm Priority), `FR-###`, `SC-###` kèm câu mô tả, số chỗ `[NEEDS CLARIFICATION`, có/không mục `## Clarifications`.

**plan.md** — là một plan đầy đủ ở mọi nơi khác: dùng chung bộ đếm `PLAN-<project>-NNN` (`known_plan_ids` phải quét cả thư mục tính năng), có `tags`/`related` theo taxonomy, xuất hiện trên Board, trong tìm kiếm và Bản đồ kiến thức. Trên trang dự án, plan có `feature` chỉ hiện trong thẻ tính năng, không lặp lại trong danh sách plan thường. Định dạng Plan Atlas hiện tại, thêm:
- frontmatter `feature: 003-product-reviews` (server gán khi tạo qua tính năng);
- mỗi task có thêm hai dòng tùy chọn: `- story: US1` và `- covers: [FR-003, SC-001]`;
- converge nối thêm task `### TASK-0xx: ...` mới vào cuối mục 04 (số tiếp nối), mỗi task có `- converge: N` (số vòng), `- gap: missing | partial | contradicts | unrequested` và `- covers: [...]`. Dùng trường thay vì heading nhóm riêng, vì parser hiện chỉ nhận heading `TASK-` cấp `###` trong mục Task Breakdown. UI gom các task cùng `converge` thành nhóm "Convergence · vòng N".

**checklists/<lĩnh-vực>.md** — theo spec-kit:
```markdown
# Security Checklist: Đánh giá sản phẩm
## Phân quyền
- [ ] CHK001 Yêu cầu về ai được sửa đánh giá đã rõ chưa? [Clarity, Spec §FR-004]
- [x] CHK002 ...
```
Nghĩa: tick = người duyệt xác nhận **văn bản yêu cầu** đạt tiêu chí, không phải "đã code xong". `requirements.md` là checklist chất lượng spec do bước specify tạo (luôn có, không phải bước tùy chọn).

**docs/*.md và các file thiết kế** — frontmatter tùy chọn do `write_doc` ghi:
```yaml
task: TASK-009          # task đã sinh ra tài liệu (nếu có)
step: implement         # bước sinh ra: plan | implement | converge | ...
title: Ghi chú API
```

**constitution.md** — theo mẫu spec-kit (Core Principles, Governance, dòng `**Version** | **Ratified** | **Last Amended**`).

## 5. Quy trình và chọn đường đi

**Khi nào dùng quy trình tính năng** (đã chốt: có ngưỡng). Việc chạm tới hành vi người dùng thấy được, hoặc có từ 2 bước trở lên → đi qua spec (`create_feature`). Việc nhỏ như sửa bug nhỏ, chỉnh cấu hình, cập nhật thư viện, dọn mã → vẫn dùng `create_plan` trơn như hiện nay, hiển thị như plan cũ. Skill điều phối nêu ngưỡng này; khi không rõ, Claude hỏi người dùng. Quy tắc cũ "ghi thêm một bản vào repo" bị bỏ hẳn cho cả plan trơn: mọi plan, spec, tài liệu chỉ lưu trong kho Plan Atlas.

**Đường tắt (luôn có):** specify → plan → tasks → implement → converge. Constitution không tính vào luồng tính năng (mỗi dự án một lần, không bắt buộc).

**Ba bước tùy chọn, bật theo dấu hiệu** (đã chốt, giữ nguyên ngưỡng):

| Bước | Bật khi |
|---|---|
| clarify | spec còn `[NEEDS CLARIFICATION]` hoặc phạm vi mơ hồ |
| checklist | đụng bảo mật, API, giao diện, hiệu năng hoặc dữ liệu — mỗi lĩnh vực một checklist |
| analyze | ≥ 2 user story, hoặc > ~15 task, hoặc dự án có constitution |

**Cách chọn:** sau specify, Claude gọi `set_track` với các bước đề xuất + lý do. Người dùng xác nhận/sửa trên web (một cú bấm) **hoặc** trả lời trong chat (Claude gọi `set_track` với `confirmed: true`). Skill yêu cầu Claude không sang bước plan khi `track.confirmed` chưa là `true`. Dấu hiệu "> 15 task" chỉ biết sau bước tasks → skill `atlas-tasks` kiểm tra lại và đề xuất bật analyze nếu cần (cập nhật `set_track`, người dùng xác nhận lại).

**Trạng thái mỗi bước — suy ra từ file, không lưu riêng:**

| Bước | Xong khi | Đang làm khi |
|---|---|---|
| specify | có `spec.md` và `track.confirmed` | có `spec.md`, chưa xác nhận đường đi |
| clarify | có `## Clarifications` và 0 chỗ `NEEDS CLARIFICATION` | có `## Clarifications`, còn chỗ chưa rõ |
| plan | có `plan.md` có mục 01–03 | — |
| checklist | mọi `checklists/*.md` (trừ `requirements.md`) tick hết | có checklist, còn mục chưa tick |
| tasks | `plan.md` có ≥ 1 task | — |
| analyze | có `analysis.md` mới hơn `plan.md` | — |
| implement | mọi task (không tính task converge chưa sinh) `done` | có task `in_progress`/`review` hoặc ≥ 1 task `done` |
| converge | vòng cuối trong `converge` có `gaps: 0` | đã có ≥ 1 vòng, vòng cuối còn gaps |

Bước tùy chọn không bật → hiển thị mờ kèm lý do bỏ qua.

Chi tiết các quy tắc trên (*quyết định của người viết*, chốt sau vòng soát):
- **Implement** tính mọi task đang có trong `plan.md`, kể cả task converge đã sinh. Một vòng converge còn gaps sinh task mới → implement quay lại "đang làm" (vòng N).
- **Converge** xong khi vòng cuối có `gaps: 0`. Vòng đó chỉ chạy được khi mọi task đã `done`.
- **Checklist** đã bật nhưng chưa có checklist lĩnh vực nào → "chưa làm" (không phải "xong").
- **Analyze**: `analysis.md` mang frontmatter `tasks_hash` = hash của tập task (id, tên, `depends_on`, `covers`; **không** tính `status`). Có `analysis.md` → xong. Hash khác hiện tại → vẫn xong nhưng gắn cờ "cũ, nên chạy lại". Không dùng mtime.
- **Bước hiện tại** (một ô "● đang ở" trên Luồng và trên thẻ tính năng) = bước đã bật **xa nhất** có hoạt động (đang làm hoặc xong); nếu bước đó đã xong thì là bước đã bật kế tiếp. Riêng vòng lặp: converge còn gaps và còn task chưa `done` → bước hiện tại là implement. Bước hiện tại có thể lùi (implement sau một vòng converge). Bước trước đó chưa xong (checklist chưa tick hết, clarify còn chỗ chưa rõ) **không** giành ô hiện tại mà hiện cờ cảnh báo trên ô của nó.
- **Đề xuất lại đường đi** (ví dụ `atlas-tasks` muốn bật analyze): `set_track` ghi `proposed` mới và đặt `confirmed: false`, nhưng frontmatter giữ `confirmed_at` của lần xác nhận đầu. Specify tính là xong khi đã có `confirmed_at`, nên không lùi về specify. Khi `confirmed: false` mà đã có `confirmed_at`, web hiện banner "Đề xuất bổ sung bước", còn Claude hỏi trong chat và chờ xác nhận trước bước tiếp theo. `PATCH /track` từ web ghi đè toàn bộ `proposed`.
- **`status` của spec**: `draft` → `active` khi tạo plan; `active` → `converged` khi `record_converge(gaps: 0)`; `converged` → `active` nếu có vòng converge mới còn gaps hoặc `update_spec` đổi nội dung.
- **Cổng checklist trước implement** tính mọi checklist, kể cả `requirements.md` (giống spec-kit). Trạng thái **bước** checklist thì không tính `requirements.md`.

**Cổng checklist trước implement** (như spec-kit): skill `atlas-implement` gọi `get_feature`; nếu còn checklist chưa tick hết thì dừng và hỏi người dùng có làm tiếp không. Web hiện cảnh báo "Chờ duyệt checklist" trên bước implement. Không chặn cứng.

**Ánh xạ superpowers:** brainstorming = specify (+ clarify); writing-plans = plan + tasks; subagent-driven-development / executing-plans = implement; verification-before-completion / requesting-code-review = một phần của converge. Khi các skill superpowers kích hoạt cùng lúc, skill Plan Atlas chỉ đạo: **nơi lưu** spec/plan/tài liệu là Plan Atlas, không phải `docs/superpowers/` trong repo; cách hỏi đáp của brainstorming vẫn dùng.

## 6. Công cụ MCP

Giữ nguyên các công cụ cũ. Thêm:

| Công cụ | Việc |
|---|---|
| `create_feature(title, short_name?, spec_md)` | cấp số NNN, tạo thư mục, ghi `spec.md` (server gán frontmatter), tạo `checklists/requirements.md` nếu được gửi kèm; trả `feature_id`, `feature` |
| `update_spec(feature_id, spec_md)` | ghi lại spec (giữ frontmatter do server quản lý: `track`, `converge`) |
| `set_track(feature_id, proposed, reasons, confirmed?)` | ghi `track` |
| `get_feature(feature_id)` | spec đã phân tích, plan, trạng thái từng bước, checklist (tổng/đã tick), danh sách tài liệu |
| `list_features(project?)` | danh sách tính năng + bước hiện tại |
| `write_doc(feature_id, path, md, task_id?, step?)` | ghi file thiết kế/tài liệu; `path` chỉ cho phép `research.md`, `data-model.md`, `quickstart.md`, `analysis.md`, `contracts/*.md`, `docs/*.md` |
| `write_checklist(feature_id, domain, md)` | tạo hoặc **nối thêm** mục vào `checklists/<domain>.md` (không xoá mục cũ; số CHK tiếp nối) |
| `record_converge(feature_id, gaps)` | thêm một vòng vào `converge`; `gaps: 0` → `status: converged` |
| `get_constitution(project)` / `update_constitution(project, md)` | đọc/ghi `constitution.md` |
| `create_plan` | thêm tham số tùy chọn `feature_id` → ghi `plan.md` trong thư mục tính năng; báo lỗi nếu tính năng đã có plan (dùng `update_plan`) |

Kiểm tra an toàn đường dẫn như `safe_plan_path` hiện có: không `..`, không đường dẫn tuyệt đối, chỉ trong thư mục tính năng. Ghi qua `write_atomic` + khoá thư mục như hiện tại.

## 7. Skill

`plan-atlas setup` cài (và `uninstall-claude` gỡ) vào `~/.claude/skills/`:

- `plan-atlas` (sửa): skill điều phối — mô tả luồng, bảng chọn đường đi, quy tắc lưu qua MCP, ánh xạ superpowers, mục **Nguồn tham khảo** (spec-kit, superpowers, giấy phép MIT của cả hai).
- 9 skill bước: `atlas-constitution`, `atlas-specify`, `atlas-clarify`, `atlas-plan`, `atlas-checklist`, `atlas-tasks`, `atlas-analyze`, `atlas-implement`, `atlas-converge`. Nội dung chuyển thể từ mẫu lệnh spec-kit (đã tóm tắt trong §4–5): clarify hỏi tối đa 5 câu, ghi `- Q: … → A: …`; checklist là "unit test cho văn bản yêu cầu", ≥ 80% mục có tham chiếu; analyze chỉ đọc, bảng `ID | Category | Severity | Location | Summary | Recommendation`, tối đa 50 phát hiện, ghi qua `write_doc(analysis.md)`; converge so mã với spec/plan, ghi task mới có `converge`/`gap`/`covers`, lặp implement → converge tới khi `gaps: 0`.
- Mẫu skill nằm trong `assets/skill/` và được nhúng vào binary như `SKILL.md.tmpl` hiện tại.

## 8. API và web

**REST mới** (đọc): `GET /api/features?project=`, `GET /api/features/{id}` (giống `get_feature`), `GET /api/features/{id}/docs/{path}`. **Ghi** (bắt buộc header `X-Plan-Atlas: 1` như hiện tại): `PATCH /api/features/{id}/checklists/{domain}/{chk}` `{checked}` — ghi lại đúng dòng `- [ ]`/`- [x]` (cơ chế giống ghi `- status:`); `PATCH /api/features/{id}/track` `{proposed, confirmed: true}`.

**Định tuyến:** `#/feature/<id>/<tab>` với tab `flow` (mặc định) | `spec` | `plan` | `checklist` | `docs`.

**Trang dự án:** thêm khối "Tính năng" (thẻ có tên, bước hiện tại, tiến độ task, cờ "chờ duyệt checklist") phía trên danh sách plan cũ.

**Tab Luồng:**
```
003-product-reviews · Đường tắt + Checklist                    ● đang ở: Implement
[✓ Specify]─►[◌ Clarify]─►[✓ Plan]─►[✓ Checklist 2/2]─►[✓ Tasks]─►[◌ Analyze]─►[● Implement 12/20]─►[○ Converge ↺2]
   │                         │           │                 │                         │
spec.md                   plan.md    security.md        TASK-001…020          TASK-013 đang làm
 US1 US2 · FR-001…008     research.md                                         └─ docs/api-notes.md (từ TASK-009)
 SC-001…003               data-model.md
```
- Ô = bước; ✓ xong, ● đang làm, ○ chưa, ◌ bỏ qua (mờ, hover thấy lý do).
- Dưới ô là tài liệu bước đó sinh ra; tài liệu có `task` treo dưới task đó. Bấm → panel bên phải (Drawer hiện có).
- Bấm một mã `FR-003` (trong tab Spec hoặc Luồng) → tô sáng task có `covers` chứa nó và tài liệu liên quan; yêu cầu không có task nào → đánh dấu "chưa có task".
- Converge hiện số vòng và số gaps mỗi vòng.
- Đề xuất đường đi chưa xác nhận → banner với nút "Xác nhận" / chỉnh bật-tắt từng bước.
- Dùng SVG tự vẽ, không thêm thư viện (như tab Flow).

**Tab Plan:** tái dùng trang plan hiện có (Document / Tasks / Flow) cho `plan.md` của tính năng; task hiện thêm chip `US1` và các mã `covers`.
**Tab Checklist:** mỗi lĩnh vực một khối, ô tick ghi thẳng vào file.
**Tab Tài liệu:** cây file của thư mục tính năng, xem bằng DocView hiện có.

**Tìm kiếm:** đưa spec, tài liệu, checklist vào FTS (`kind` mới: `feature`, `doc`).
**i18n:** mọi chuỗi mới có en + vi.

## 9. README và trang giới thiệu

Sau khi tính năng hoàn thành:
- `README.md` và `README.vi.md`: thêm mục "Cài Plan Atlas thì nó làm gì" — mô tả quy trình (sơ đồ luồng), đường tắt và 3 bước tùy chọn, bố cục kho, danh sách skill/công cụ MCP được cài, mục **Nguồn tham khảo** (spec-kit, superpowers). Cập nhật Features, Plan format, Architecture.
- `site/index.html` + `site/main.js` (chuỗi i18n en/vi): thêm phần giới thiệu quy trình spec → plan → task → implement → converge và tab Luồng; ảnh chụp mới trong `site/assets/shots/` (sáng/tối, en/vi theo cách đặt tên hiện có).

## 10. Ràng buộc

- Không phá plan cũ: ID, đường dẫn, nội dung giữ nguyên; thêm test hồi quy cho phân loại file (§4.2).
- Hook không đổi; vẫn thoát mã 0 ≤ 200 ms.
- Bảo mật server giữ nguyên (127.0.0.1, kiểm tra Host, header ghi).
- Kiểu dữ liệu Rust → TypeScript qua `ts-rs` như hiện tại.

## 11. Để lại cho người xây

- Cách lưu tính năng trong SQLite (bảng `features`, `docs`, `checklist_items`, ...) và lược đồ v3.
- Tên chính xác các trường JSON trả về, cấu trúc module Rust (`src/feature/`?).
- Bố cục chi tiết và màu của tab Luồng trong khuôn khổ token thiết kế hiện có.
- Nội dung chi tiết từng skill `atlas-*` (chuyển thể từ spec-kit, giữ các quy tắc đã nêu).
- Thứ tự triển khai (gợi ý: kho + parser → MCP → skill → API → web → README/site).
